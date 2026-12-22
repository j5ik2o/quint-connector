namespace QuintConnector.Xunit;

/// <summary>The report of a replay that passed.</summary>
/// <param name="Seed">The seed of the traces, when it is known.</param>
/// <param name="Traces">One entry for each trace, in order. There is at least one.</param>
public sealed record ReplayReport(string? Seed, IReadOnlyList<ReplayedTrace> Traces);

/// <summary>A trace that passed.</summary>
/// <param name="TraceIndex">The position of the trace in the replay, from 0.</param>
/// <param name="StepsChecked">How many steps were compared after the initial state.</param>
public sealed record ReplayedTrace(int TraceIndex, int StepsChecked);

/// <summary>
/// The first failure that the core found (<c>spec/replay-protocol.md</c> §4). A property that does not apply is
/// <c>null</c>.
/// </summary>
public sealed record ReplayFailure
{
    /// <summary>For example <c>Divergence</c> or <c>DriverError</c>.</summary>
    public required string Kind { get; init; }

    /// <summary>The position of the trace in the replay, from 0.</summary>
    public int? TraceIndex { get; init; }

    /// <summary>The step in the trace. Step 0 is the initial state.</summary>
    public int? StepIndex { get; init; }

    /// <summary>The action of the step.</summary>
    public string? Action { get; init; }

    /// <summary>The first compared field that differs or is missing.</summary>
    public string? Field { get; init; }

    /// <summary>The value in the specification, for a divergence.</summary>
    public QuintValue? Expected { get; init; }

    /// <summary>The value in the implementation, for a divergence.</summary>
    public QuintValue? Actual { get; init; }

    /// <summary><c>Specification</c>, <c>Implementation</c>, or <c>Both</c>, for a missing field.</summary>
    public string? MissingFrom { get; init; }

    /// <summary>What went wrong, for the other failures.</summary>
    public string? Reason { get; init; }

    /// <summary>The failure in one line, in the words of the core.</summary>
    public override string ToString()
    {
        var position = string.Join(' ', new[]
        {
            TraceIndex is null ? null : $"trace {TraceIndex}",
            StepIndex is null ? null : $"step {StepIndex}",
            Action is null ? null : $"action {Action}",
        }.Where(part => part is not null));
        var problem = Kind switch
        {
            "Divergence" => $"field {Field} diverged: expected {Expected}, actual {Actual}",
            "MissingField" => $"field {Field} is missing from {MissingFrom switch
            {
                "Specification" => "the specification state",
                "Implementation" => "the implementation state",
                _ => "both states",
            }}",
            "UnknownAction" => "the driver does not know this action",
            "EmptyTrace" => "the trace has no states",
            _ => $"{Kind}: {Reason}",
        };
        return position.Length == 0 ? problem : $"{position}: {problem}";
    }
}

/// <summary>The replay failed, or it could not take place. Either way, the test must fail.</summary>
public sealed class ReplayFailedException : Exception
{
    internal ReplayFailedException(string message, Exception? innerException = null)
        : base(message, innerException)
    {
    }

    internal ReplayFailedException(ReplayFailure failure, string? seed)
        : base(seed is null ? failure.ToString() : $"{failure} (seed {seed})")
    {
        Failure = failure;
        Seed = seed;
    }

    /// <summary>What the core reported, or <c>null</c> when there was no replay.</summary>
    public ReplayFailure? Failure { get; }

    /// <summary>The seed of the traces, when it is known.</summary>
    public string? Seed { get; }
}
