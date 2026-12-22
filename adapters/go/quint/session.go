// SPDX-License-Identifier: Apache-2.0 OR MIT

package quint

import (
	"bufio"
	"errors"
	"fmt"
	"io"
	"reflect"
	"runtime/debug"
	"slices"
	"strings"
)

type phase int

const (
	// awaitHello lasts until the first request, also if that request fails.
	awaitHello phase = iota
	// awaitShutdown: the first request failed, or the program speaks another version.
	awaitShutdown
	// awaitInit: no trace is running, because none has started or because a request failed.
	awaitInit
	inTrace
)

// session is the driver side of spec/sidecar-protocol.md: one reply for each request, in the order of the protocol.
type session struct {
	config Config
	init   InitFunc
	log    io.Writer

	phase phase
	// driver is nil when no trace is running.
	driver Driver
	// lastDriver finds an InitFunc that returns the same driver again.
	lastDriver Driver
	hadTrace   bool
	// trace is the index of the last init. It is valid if hadTrace is true.
	trace    uint64
	nextStep uint64
}

// serve answers requests until shutdown or the end of the input, and returns the exit code.
func (s *session) serve(requests io.Reader, replies io.Writer) int {
	// Without a shutdown request, a trace can still be open.
	defer s.abandonTrace()
	lines := bufio.NewReader(requests)
	for {
		line, err := lines.ReadBytes('\n')
		if err != nil {
			// A last line without a line feed is not a request.
			s.report(fmt.Errorf("standard input ended without a shutdown request: %w", err))
			return 1
		}
		reply, isLast, err := s.answer(line)
		if _, err := replies.Write(append(reply, '\n')); err != nil {
			s.report(fmt.Errorf("cannot write a reply: %w", err))
			return 1
		}
		if err != nil {
			// This can block, so it comes after the reply with the reason.
			s.abandonTrace()
			if isLast {
				return 1
			}
		}
		if isLast {
			return 0
		}
	}
}

// answer returns the reply to a request, and whether the request was shutdown. The error is already in the reply.
func (s *session) answer(line []byte) (reply []byte, isLast bool, err error) {
	err = s.protect(func() error {
		request, err := parseRequest(line)
		if err != nil {
			return err
		}
		_, isLast = request.(shutdownRequest)
		reply, err = s.handle(request)
		return err
	})
	if err == nil {
		return reply, isLast, nil
	}
	s.report(err)
	if s.phase == awaitHello {
		s.phase = awaitShutdown
	}
	reason := strings.ToValidUTF8(fmt.Sprint(err), "\uFFFD")
	if strings.TrimSpace(reason) == "" {
		reason = fmt.Sprintf("an error of type %T without a message", err)
	}
	reply, _ = appendString([]byte(`{"ok":false,"error":`), reason)
	return append(reply, '}'), isLast, err
}

func (s *session) handle(request any) ([]byte, error) {
	switch request := request.(type) {
	case helloRequest:
		return s.hello(request)
	case initRequest:
		return s.start(request)
	case stepRequest:
		return s.step(request)
	default:
		// The program can send shutdown at any time, because it also does so after a failure.
		return []byte(`{"ok":true}`), s.endTrace()
	}
}

func (s *session) hello(request helloRequest) ([]byte, error) {
	if s.phase != awaitHello {
		return nil, errors.New("hello is not the first request")
	}
	reply, err := appendNames([]byte(`{"ok":true,"protocol_version":`+protocolVersion+`,"compare_fields":`), s.config.CompareFields)
	if err != nil {
		return nil, err
	}
	reply, err = appendNames(append(reply, `,"known_actions":`...), s.config.KnownActions)
	if err != nil {
		return nil, err
	}
	s.phase = awaitShutdown
	if request.sameVersion {
		s.phase = awaitInit
	}
	return append(reply, '}'), nil
}

func (s *session) start(request initRequest) ([]byte, error) {
	if s.phase != awaitInit && s.phase != inTrace {
		return nil, errors.New("init came before a successful hello")
	}
	// The first index that a process sees is not always 0.
	if s.hadTrace && (request.trace == 0 || request.trace-1 != s.trace) {
		return nil, fmt.Errorf("trace %d does not follow trace %d", request.trace, s.trace)
	}
	s.hadTrace, s.trace, s.nextStep = true, request.trace, 1
	if err := s.endTrace(); err != nil {
		return nil, err
	}
	driver, err := s.init(request.picks)
	if err != nil {
		return nil, err
	}
	if driver == nil {
		return nil, errors.New("the InitFunc returned no driver")
	}
	if isSame(driver, s.lastDriver) {
		return nil, errors.New("the InitFunc must create a new driver for each trace")
	}
	s.driver, s.lastDriver, s.phase = driver, driver, inTrace
	return s.project()
}

func (s *session) step(request stepRequest) ([]byte, error) {
	if s.phase != inTrace {
		return nil, errors.New("step came without a successful init")
	}
	if request.trace != s.trace || request.step != s.nextStep {
		return nil, fmt.Errorf("expected step %d of trace %d, but got step %d of trace %d",
			s.nextStep, s.trace, request.step, request.trace)
	}
	if !slices.Contains(s.config.KnownActions, request.action) {
		return nil, fmt.Errorf("unknown action %q", request.action)
	}
	s.nextStep++
	if err := s.driver.Step(request.action, request.picks); err != nil {
		return nil, err
	}
	return s.project()
}

func (s *session) project() ([]byte, error) {
	state, err := s.driver.Project()
	if err != nil {
		return nil, err
	}
	if state == nil {
		return nil, errors.New("Project returned no state")
	}
	// One object, the message, is around the state.
	reply, err := appendFields([]byte(`{"ok":true,"state":`), state, 1)
	return append(reply, '}'), err
}

// endTrace makes every step impossible until the next init.
func (s *session) endTrace() error {
	driver := s.driver
	s.driver = nil
	if s.phase == inTrace {
		s.phase = awaitInit
	}
	if closer, ok := driver.(io.Closer); ok {
		return closer.Close()
	}
	return nil
}

// abandonTrace ends the trace after a failure. A second failure must not hide the first one.
func (s *session) abandonTrace() {
	if err := s.protect(s.endTrace); err != nil {
		s.report(err)
	}
}

// protect turns a panic of the driver into an error, and logs its stack.
func (s *session) protect(action func() error) (err error) {
	defer func() {
		if value := recover(); value != nil {
			fmt.Fprintf(s.log, "%s", debug.Stack())
			err = fmt.Errorf("panic: %v", value)
		}
	}()
	return action()
}

func (s *session) report(err error) {
	fmt.Fprintln(s.log, "quint-connector:", err)
}

func appendNames(out []byte, names []string) ([]byte, error) {
	out = append(out, '[')
	for i, name := range names {
		if i > 0 {
			out = append(out, ',')
		}
		var err error
		if out, err = appendString(out, name); err != nil {
			return nil, err
		}
	}
	return append(out, ']'), nil
}

// isSame compares pointers only. Two pointers to an empty struct can be equal without being the same driver.
func isSame(driver, last Driver) bool {
	pointer := reflect.ValueOf(driver)
	return pointer.Kind() == reflect.Pointer && pointer.Type().Elem().Size() > 0 && driver == last
}
