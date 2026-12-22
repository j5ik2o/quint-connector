// Sidecar-protocol specification.
//
// This Quint specification is the behaviour master for the exchange
// between the core and a language driver in another process (see
// spec/sidecar-protocol.md). It models two peers and the pipes between
// them:
//
//   - the core sends one request and waits for one reply line, for
//     `hello`, `init`, `step`, and `shutdown`, in that order;
//   - the driver answers each request, but it can also give a wrong
//     answer, write an extra line, write an unreadable line, or exit at
//     any moment;
//   - the core can stop waiting at any moment (a timeout). A driver that
//     never answers is a run in which only the timeout can happen.
//
// The key property is `passMeansEveryStateCompared`: the core reports a
// pass only if every state of every trace was compared and was equal.
//
// The core decides only from the lines that it reads. `compared`, `faults`,
// and `extraLines` are history variables. The core never reads them.
//
// Not modelled: the text of the messages, ITF decoding, more than one
// field in the comparison scope, `--restart-per-trace` (each process sees
// the same exchange), and the cleanup after a failure (it cannot change
// the result).
//
// Known limit: a reply does not name its request. A driver that writes a
// reply too early, and then leaves the request without an answer, cannot be
// told from a correct one. `passMeansOneReplyPerRequest` says exactly this.
//
// Documented bounds: at most two traces, at most three states in a trace,
// and at most two faults or extra lines in a run. The transition function of the core
// does not depend on these bounds.

module sidecar {
  type Position = { trace: int, step: int }

  // The compared field, as the driver projects it.
  type Field = Missing | Present(int)

  // One state of a trace. `Unlisted`: its action is not in `known_actions`.
  type SpecState = Listed(int) | Unlisted

  type Request = Hello | Init(int) | Step(Position) | Shutdown

  type Reply =
    | HelloOk({ version: int, fields: int, actions: int })
    | StateOk(Field)
    | ShutdownOk
    | NotOk
    // Not JSON, the wrong keys, or a value that does not decode.
    | Malformed

  // What the core sees when it waits. `Eof` carries the exit code.
  type Input = Line(Reply) | Eof(int) | Expired

  type Kind =
    | Divergence
    | MissingField
    | EmptyTrace
    | UnknownAction
    | DriverError
    | InvalidConfig
    // Not a failure of a replay: the core refuses to start.
    | NoTraces

  type Failure = { kind: Kind, at: Position }

  type Core =
    | AwaitHello
    | AwaitState(Position)
    | AwaitShutdown
    | AwaitExit
    | Passed
    | Failed(Failure)

  // The next phase of the core, and the request it sends to get there.
  type Decision = { core: Core, send: List[Request] }

  pure val VERSION = 1
  // The position of a failure outside every trace. A step of -1 alone means
  // that the failure belongs to a trace but to no step.
  pure val NOWHERE: Position = { trace: -1, step: -1 }

  pure def failAt(kind: Kind, at: Position): Decision =
    { core: Failed({ kind: kind, at: at }), send: List() }

  // Ask for the state at `at`, or finish when no trace is left.
  pure def request(traces: List[List[SpecState]], at: Position): Decision =
    if (at.trace == traces.length()) { core: AwaitShutdown, send: List(Shutdown) }
    else if (traces[at.trace].length() == 0) failAt(EmptyTrace, { ...at, step: -1 })
    else match traces[at.trace][at.step] {
      | Unlisted => failAt(UnknownAction, at)
      | Listed(_) => {
          core: AwaitState(at),
          send: List(if (at.step == 0) Init(at.trace) else Step(at)),
        }
    }

  pure def following(traces: List[List[SpecState]], at: Position): Position =
    if (at.step + 1 < traces[at.trace].length()) { ...at, step: at.step + 1 }
    else { trace: at.trace + 1, step: 0 }

  pure def matches(expected: SpecState, actual: Field): bool =
    match expected {
      | Unlisted => false
      | Listed(e) => match actual {
          | Missing => false
          | Present(a) => e == a
        }
    }

  pure def onHello(traces: List[List[SpecState]], input: Input): Decision =
    match input {
      | Line(reply) => match reply {
          | HelloOk(h) =>
              if (h.version != VERSION or h.fields == 0 or h.actions == 0)
                failAt(InvalidConfig, NOWHERE)
              else request(traces, { trace: 0, step: 0 })
          | _ => failAt(DriverError, NOWHERE)
        }
      | _ => failAt(DriverError, NOWHERE)
    }

  pure def onState(traces: List[List[SpecState]], at: Position, input: Input): Decision =
    match input {
      | Line(reply) => match reply {
          | StateOk(actual) =>
              if (matches(traces[at.trace][at.step], actual)) request(traces, following(traces, at))
              else if (actual == Missing) failAt(MissingField, at)
              else failAt(Divergence, at)
          | _ => failAt(DriverError, at)
        }
      | _ => failAt(DriverError, at)
    }

  pure def onShutdown(input: Input): Decision =
    if (input == Line(ShutdownOk)) { core: AwaitExit, send: List() }
    else failAt(DriverError, NOWHERE)

  pure def onExit(input: Input): Decision =
    if (input == Eof(0)) { core: Passed, send: List() }
    else failAt(DriverError, NOWHERE)

  // The core as a total function: every input has a result in every phase.
  pure def decide(traces: List[List[SpecState]], phase: Core, input: Input): Decision =
    match phase {
      | AwaitHello => onHello(traces, input)
      | AwaitState(at) => onState(traces, at, input)
      | AwaitShutdown => onShutdown(input)
      | AwaitExit => onExit(input)
      | Passed => { core: phase, send: List() }
      | Failed(_) => { core: phase, send: List() }
    }

  type Driver = Running | ShutDown | Exited(int)

  var traces: List[List[SpecState]]
  var core: Core
  var driver: Driver
  // The pipe to the driver, and the pipe back. Both keep their order.
  var requests: List[Request]
  var replies: List[Reply]
  // History: the states that were compared and were equal.
  var compared: Set[Position]
  // History: timeouts, bad replies, and non-zero exits. A state that differs
  // or lacks the field is not a fault of the exchange.
  var faults: int
  // History: lines that the driver wrote without a request.
  var extraLines: int

  pure val sampleTraces: Set[List[List[SpecState]]] = Set(
    List(List(Listed(0))),
    List(List(Listed(0), Listed(1), Listed(1))),
    List(List(Listed(0), Listed(1)), List(Listed(0), Listed(0))),
    List(List(Listed(0)), List()),
    List(List(Listed(0), Unlisted)),
    List()
  )

  action initWith(someTraces: List[List[SpecState]]): bool = all {
    traces' = someTraces,
    core' = if (someTraces.length() == 0) failAt(NoTraces, NOWHERE).core else AwaitHello,
    driver' = Running,
    requests' = if (someTraces.length() == 0) List() else List(Hello),
    replies' = List(),
    compared' = Set(),
    faults' = 0,
    extraLines' = 0,
  }

  action init = {
    nondet someTraces = sampleTraces.oneOf()
    initWith(someTraces)
  }

  val waiting: bool = match core {
    | Passed => false
    | Failed(_) => false
    | _ => true
  }

  // The core consumes one input. `compared` is computed from the trace and
  // from the reply, not from the decision.
  action consume(input: Input): bool = {
    val decision = decide(traces, core, input)
    all {
      waiting,
      core' = decision.core,
      requests' = requests.concat(decision.send),
      compared' = match core {
        | AwaitState(at) => match input {
            | Line(reply) => match reply {
                | StateOk(actual) =>
                    if (matches(traces[at.trace][at.step], actual)) compared.union(Set(at))
                    else compared
                | _ => compared
              }
            | _ => compared
          }
        | _ => compared
      },
      traces' = traces,
      driver' = driver,
      extraLines' = extraLines,
    }
  }

  action coreReads: bool = all {
    replies.length() > 0,
    consume(Line(replies.head())),
    replies' = replies.tail(),
    faults' = faults,
  }

  action coreReadsEof: bool = all {
    replies.length() == 0,
    match driver {
      | Exited(code) => consume(Eof(code))
      | _ => all { false, consume(Expired) }
    },
    replies' = replies,
    faults' = faults,
  }

  action coreTimesOut: bool = all {
    consume(Expired),
    replies' = replies,
    faults' = faults + 1,
  }

  // The driver writes one line.
  action write(reply: Reply): bool = all {
    replies' = replies.append(reply),
    faults' = if (badReplies.contains(reply)) faults + 1 else faults,
    traces' = traces,
    core' = core,
    compared' = compared,
  }

  // The driver takes one request and answers it.
  action answer(reply: Reply): bool = all {
    driver == Running,
    requests.length() > 0,
    write(reply),
    extraLines' = extraLines,
    requests' = requests.tail(),
    driver' = if (requests.head() == Shutdown) ShutDown else Running,
  }

  action answerState(actual: Field): bool = all {
    requests.length() > 0,
    match requests.head() {
      | Init(_) => true
      | Step(_) => true
      | _ => false
    },
    answer(StateOk(actual)),
  }

  pure val goodHello: Reply = HelloOk({ version: VERSION, fields: 1, actions: 2 })

  // The answer of a correct driver over a correct implementation.
  val correctReply: Reply =
    if (requests.length() == 0) Malformed
    else match requests.head() {
      | Hello => goodHello
      | Init(t) => StateOk(expectedField({ trace: t, step: 0 }))
      | Step(at) => StateOk(expectedField(at))
      | Shutdown => ShutdownOk
    }

  def expectedField(at: Position): Field =
    match traces[at.trace][at.step] {
      | Listed(value) => Present(value)
      | Unlisted => Missing
    }

  action answerCorrectly: bool = answer(correctReply)

  pure val badReplies: Set[Reply] = Set(
    NotOk,
    Malformed,
    HelloOk({ version: VERSION + 1, fields: 1, actions: 2 }),
    HelloOk({ version: VERSION, fields: 0, actions: 2 }),
    HelloOk({ version: VERSION, fields: 1, actions: 0 })
  )

  pure val anyReply: Set[Reply] =
    badReplies.union(Set(goodHello, StateOk(Present(0)), StateOk(Present(1)), ShutdownOk))

  // A line that answers no request.
  action writeExtra(reply: Reply): bool = all {
    match driver {
      | Exited(_) => false
      | _ => true
    },
    write(reply),
    extraLines' = extraLines + 1,
    requests' = requests,
    driver' = driver,
  }

  action exit(code: int): bool = all {
    match driver {
      | Exited(_) => false
      | _ => true
    },
    driver' = Exited(code),
    faults' = if (code == 0) faults else faults + 1,
    extraLines' = extraLines,
    traces' = traces,
    core' = core,
    requests' = requests,
    replies' = replies,
    compared' = compared,
  }

  action fault: bool = {
    nondet bad = badReplies.oneOf()
    nondet extra = anyReply.oneOf()
    nondet code = Set(0, 1).oneOf()
    all {
      faults + extraLines < 2,
      any {
        answer(bad),
        writeExtra(extra),
        exit(code),
        coreTimesOut,
      },
    }
  }

  action step = {
    nondet actual = Set(Missing, Present(0), Present(1)).oneOf()
    // Makes failures rare, so that random runs often reach the end. Every
    // interleaving stays possible.
    nondet dice = 1.to(8).oneOf()
    any {
      coreReads,
      coreReadsEof,
      answerCorrectly,
      all { driver == ShutDown, exit(0) },
      all { dice == 1, answerState(actual) },
      all { dice <= 2, fault },
    }
  }

  val allStates: Set[Position] =
    traces.indices().map(t => traces[t].indices().map(s => { trace: t, step: s })).flatten()

  // The key property. A run with no trace, or with an empty trace, is not a
  // pass.
  val passMeansEveryStateCompared: bool =
    core == Passed implies and {
      traces.length() > 0,
      traces.indices().forall(t => traces[t].length() > 0),
      compared == allStates,
    }

  // An unreadable line, an error reply, a timeout, and a non-zero exit all
  // prevent a pass. So does an extra line, and so does a request without an
  // answer, unless one stands in for the other (see "Known limit").
  // When the core has stopped, `requests` holds the unanswered requests.
  val passMeansOneReplyPerRequest: bool =
    core == Passed implies faults == 0 and extraLines == requests.length()

  // The core does not fail a correct driver over a correct implementation.
  val failureHasCause: bool = match core {
    | Failed(f) => or {
        f.kind != DriverError and f.kind != InvalidConfig,
        faults > 0,
        extraLines > 0,
        // The driver exited with a request unanswered.
        requests.length() > 0,
      }
    | _ => true
  }

  // A failure of a state names the first state that was not compared.
  val failureNamesFirstUncompared: bool = match core {
    | Failed(f) =>
        f.at != NOWHERE implies and {
          not(compared.contains(f.at)),
          allStates.filter(p => p.trace < f.at.trace or (p.trace == f.at.trace and p.step < f.at.step))
            == compared,
        }
    | _ => true
  }

  val inv: bool = and {
    passMeansEveryStateCompared,
    passMeansOneReplyPerRequest,
    failureHasCause,
    failureNamesFirstUncompared,
  }

  def failedWith(kind: Kind): bool = match core {
    | Failed(f) => f.kind == kind
    | _ => false
  }

  // --- Tests ---

  pure val oneTrace: List[List[SpecState]] = List(List(Listed(0), Listed(1)))
  pure val twoTraces: List[List[SpecState]] =
    List(List(Listed(0), Listed(1)), List(Listed(0), Listed(0)))

  val failure: Failure = match core {
    | Failed(f) => f
    | _ => { kind: NoTraces, at: NOWHERE }
  }

  action exchange: bool = answerCorrectly.then(coreReads)
  // The handshake and both states of `oneTrace`. `shutdown` was sent.
  action replayOneTrace: bool = initWith(oneTrace).then(3.reps(_ => exchange))

  run passTest =
    replayOneTrace
      .then(exchange)
      .then(exit(0))
      .expect(core == AwaitExit)
      .then(coreReadsEof)
      .expect(core == Passed and compared == allStates)

  // A second trace starts with `init` in the same process.
  run twoTracesTest =
    initWith(twoTraces)
      .then(3.reps(_ => exchange))
      .expect(requests == List(Init(1)))
      .then(3.reps(_ => exchange))
      .then(exit(0))
      .then(coreReadsEof)
      .expect(core == Passed and compared.size() == 4)

  run divergenceTest =
    initWith(oneTrace)
      .then(2.reps(_ => exchange))
      .then(answerState(Present(2)))
      .then(coreReads)
      .expect(failure == { kind: Divergence, at: { trace: 0, step: 1 } })
      // The failure is final.
      .then(coreTimesOut)
      .fail()

  run missingFieldTest =
    initWith(oneTrace)
      .then(exchange)
      .then(answerState(Missing))
      .then(coreReads)
      .expect(failure == { kind: MissingField, at: { trace: 0, step: 0 } })

  run driverErrorTest =
    initWith(oneTrace)
      .then(2.reps(_ => exchange))
      .then(answer(NotOk))
      .then(coreReads)
      .expect(failure == { kind: DriverError, at: { trace: 0, step: 1 } })

  run malformedReplyTest =
    initWith(oneTrace)
      .then(exchange)
      .then(answer(Malformed))
      .then(coreReads)
      .expect(failure == { kind: DriverError, at: { trace: 0, step: 0 } })

  // A log line on stdout is read as the reply to `hello`.
  run logLineBeforeHelloTest =
    initWith(oneTrace)
      .then(writeExtra(Malformed))
      .then(exchange)
      .expect(failure == { kind: DriverError, at: NOWHERE })

  run versionMismatchTest =
    initWith(oneTrace)
      .then(answer(HelloOk({ version: 2, fields: 1, actions: 2 })))
      .then(coreReads)
      .expect(failure == { kind: InvalidConfig, at: NOWHERE })

  run emptyScopeTest =
    initWith(oneTrace)
      .then(answer(HelloOk({ version: VERSION, fields: 0, actions: 2 })))
      .then(coreReads)
      .expect(failure == { kind: InvalidConfig, at: NOWHERE })

  // The extra line equals the next state, so the comparison succeeds one
  // line early. The line that is left over then fails the shutdown.
  run extraReplyTest =
    initWith(List(List(Listed(0), Listed(0))))
      .then(exchange)
      .then(writeExtra(StateOk(Present(0))))
      .then(2.reps(_ => exchange))
      .expect(core == AwaitShutdown and compared == allStates)
      .then(coreReads)
      .expect(failure == { kind: DriverError, at: NOWHERE })

  // The known limit: the early line stands in for the missing reply. Every
  // state was still compared.
  run answerAheadTest =
    replayOneTrace
      .then(writeExtra(ShutdownOk))
      .then(exit(0))
      .then(coreReads)
      .then(coreReadsEof)
      .expect(core == Passed and compared == allStates and extraLines == requests.length())

  run outputAfterShutdownTest =
    replayOneTrace
      .then(exchange)
      .then(writeExtra(ShutdownOk))
      .then(exit(0))
      .then(coreReads)
      .expect(failure == { kind: DriverError, at: NOWHERE })

  run timeoutTest =
    initWith(oneTrace)
      .then(2.reps(_ => exchange))
      .then(coreTimesOut)
      .expect(failure == { kind: DriverError, at: { trace: 0, step: 1 } })

  // Exit code 0 does not turn an early exit into a pass.
  run earlyExitTest =
    replayOneTrace
      .then(exit(0))
      .then(coreReadsEof)
      .expect(failure == { kind: DriverError, at: NOWHERE })

  run nonZeroExitTest =
    replayOneTrace
      .then(exchange)
      .then(exit(1))
      .then(coreReadsEof)
      .expect(failure == { kind: DriverError, at: NOWHERE })

  // An unknown action is never sent to the driver.
  run unknownActionTest =
    initWith(List(List(Listed(0), Unlisted)))
      .then(2.reps(_ => exchange))
      .expect(failure == { kind: UnknownAction, at: { trace: 0, step: 1 } } and requests == List())

  run emptyTraceTest =
    initWith(List(List()))
      .then(exchange)
      .expect(failure == { kind: EmptyTrace, at: { trace: 0, step: -1 } })

  run noTracesTest =
    initWith(List())
      .expect(failedWith(NoTraces))
}
