using System.Buffers;
using System.Runtime.CompilerServices;
using System.Text.Json;

namespace QuintConnector;

/// <summary>The driver side of <c>spec/sidecar-protocol.md</c>: one reply for each request, and nothing else.</summary>
internal sealed class RequestLoop(DriverConfig config, Func<Picks, IDriver> init, TextWriter log)
{
    public const long ProtocolVersion = 1;

    // Weak, so that the implementations of earlier traces can be collected.
    private readonly ConditionalWeakTable<IDriver, object?> _usedDrivers = [];

    // `hello` can only be the first request, also if that request failed.
    private bool _awaitsHello = true;

    // The version that the core named in `hello`.
    private long? _coreVersion;
    private Trace? _trace;

    // Null until the first `init`, which can have any index.
    private long? _nextTrace;

    /// <summary>Serves requests until <c>shutdown</c> or the end of the input, and returns the exit code.</summary>
    public int Run(Stream input, Stream output)
    {
        using var lines = new BufferedStream(input);
        while (ReadLine(lines) is { } line)
        {
            var (reply, isFailure, exitCode) = Answer(line);
            try
            {
                output.Write(reply);
                output.Flush();
            }
            finally
            {
                if (isFailure)
                {
                    // This can block, so it comes after the reply with the reason.
                    AbandonTrace();
                }
            }

            if (exitCode is { } code)
            {
                return code;
            }
        }

        log.WriteLine("quint-connector: standard input ended without a shutdown request");
        AbandonTrace();
        return 1;
    }

    private static byte[]? ReadLine(BufferedStream input)
    {
        var line = new ArrayBufferWriter<byte>();
        for (var next = input.ReadByte(); next >= 0; next = input.ReadByte())
        {
            if (next == '\n')
            {
                return line.WrittenSpan.ToArray();
            }

            line.Write([(byte)next]);
        }

        // A last line without a line feed is not a request.
        return null;
    }

    private (byte[] Reply, bool IsFailure, int? ExitCode) Answer(byte[] line)
    {
        Request? request = null;
        try
        {
            request = Request.Parse(line);
            return request switch
            {
                Request.Hello hello => (Hello(hello), false, null),
                Request.Init start => (Init(start), false, null),
                Request.Step step => (Step(step), false, null),
                Request.Shutdown => (Shutdown(), false, 0),
                _ => throw new InvalidOperationException($"no handler for {request.GetType()}"),
            };
        }
        catch (Exception e)
        {
            log.WriteLine(e);
            _awaitsHello = false;
            var reason = string.IsNullOrWhiteSpace(e.Message) ? e.GetType().ToString() : e.Message;
            return (Encode(json =>
            {
                json.WriteBoolean("ok", false);
                json.WriteString("error", reason);
            }), true, request is Request.Shutdown ? 1 : null);
        }
    }

    private byte[] Hello(Request.Hello request)
    {
        if (!_awaitsHello)
        {
            throw new InvalidOperationException("hello is not the first request");
        }

        _awaitsHello = false;
        _coreVersion = request.ProtocolVersion;
        return Encode(json =>
        {
            json.WriteBoolean("ok", true);
            json.WriteNumber("protocol_version", ProtocolVersion);
            WriteNames(json, "compare_fields", config.CompareFields);
            WriteNames(json, "known_actions", config.KnownActions);
        });
    }

    private byte[] Init(Request.Init request)
    {
        if (_coreVersion != ProtocolVersion)
        {
            throw new InvalidOperationException("init came before a hello with a version that this driver speaks");
        }

        if (_nextTrace is { } expected && request.TraceIndex != expected)
        {
            throw new InvalidOperationException($"expected trace {expected}, but got trace {request.TraceIndex}");
        }

        _nextTrace = request.TraceIndex + 1;
        EndTrace();
        var driver = init(request.Picks) ?? throw new InvalidOperationException("init returned no driver");
        if (!_usedDrivers.TryAdd(driver, null))
        {
            throw new InvalidOperationException("init must create a new driver for each trace");
        }

        _trace = new Trace(driver, request.TraceIndex);
        return State(driver);
    }

    private byte[] Step(Request.Step request)
    {
        var trace = _trace ?? throw new InvalidOperationException("step came without a trace that init started");
        if (request.TraceIndex != trace.Index || request.StepIndex != trace.NextStep)
        {
            throw new InvalidOperationException(
                $"expected step {trace.NextStep} of trace {trace.Index}, "
                + $"but got step {request.StepIndex} of trace {request.TraceIndex}");
        }

        if (!config.KnownActions.Contains(request.Action))
        {
            throw new InvalidOperationException($"unknown action '{request.Action}'");
        }

        trace.Driver.Step(request.Action, request.Picks);
        trace.NextStep++;
        return State(trace.Driver);
    }

    private byte[] Shutdown()
    {
        EndTrace();
        return Encode(json => json.WriteBoolean("ok", true));
    }

    private void EndTrace()
    {
        var trace = _trace;
        _trace = null;
        (trace?.Driver as IDisposable)?.Dispose();
    }

    /// <summary>Ends the trace after a failure. A second failure must not hide the first one.</summary>
    private void AbandonTrace()
    {
        try
        {
            EndTrace();
        }
        catch (Exception e)
        {
            log.WriteLine(e);
        }
    }

    private static byte[] State(IDriver driver)
    {
        var state = driver.Project() ?? throw new InvalidOperationException("Project returned no state");
        return Encode(json =>
        {
            json.WriteBoolean("ok", true);
            json.WritePropertyName("state");
            ValueCodec.WriteFields(json, state);
        });
    }

    private static void WriteNames(Utf8JsonWriter json, string key, IEnumerable<string> names)
    {
        json.WriteStartArray(key);
        foreach (var name in names)
        {
            ValueCodec.WriteString(json, name);
        }

        json.WriteEndArray();
    }

    /// <summary>Encodes a whole reply before any of it is written, so a failure never leaves half a line.</summary>
    private static byte[] Encode(Action<Utf8JsonWriter> writeMembers)
    {
        var line = new ArrayBufferWriter<byte>();
        using (var json = new Utf8JsonWriter(line, new JsonWriterOptions { MaxDepth = ValueCodec.MaxDepth }))
        {
            json.WriteStartObject();
            writeMembers(json);
            json.WriteEndObject();
        }

        line.Write("\n"u8);
        return line.WrittenSpan.ToArray();
    }

    private sealed class Trace(IDriver driver, long index)
    {
        public IDriver Driver => driver;

        public long Index => index;

        public long NextStep { get; set; } = 1;
    }
}
