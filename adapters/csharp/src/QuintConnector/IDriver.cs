namespace QuintConnector;

/// <summary>
/// Connects one fresh implementation to the actions of a specification, for one trace. If a driver implements
/// <see cref="IDisposable"/>, the library disposes it when the trace ends.
/// </summary>
/// <remarks>Throw an exception for anything that goes wrong. The replay then fails with its message.</remarks>
public interface IDriver
{
    /// <summary>Executes one action on the implementation, and returns when its effect is complete.</summary>
    /// <param name="action">One of <see cref="DriverConfig.KnownActions"/>.</param>
    /// <param name="picks">The nondeterministic picks of the action.</param>
    void Step(string action, Picks picks);

    /// <summary>
    /// Reads the state of the implementation, with a field for each of <see cref="DriverConfig.CompareFields"/>.
    /// </summary>
    QuintRecord Project();
}

/// <summary>What the core must know before a replay. It rejects an empty list.</summary>
/// <param name="CompareFields">The state fields that the core compares, in order.</param>
/// <param name="KnownActions">The actions that <see cref="IDriver.Step"/> accepts, without <c>init</c>.</param>
public sealed record DriverConfig(IReadOnlyList<string> CompareFields, IReadOnlyList<string> KnownActions)
{
    /// <summary>The state fields that the core compares, in order.</summary>
    public IReadOnlyList<string> CompareFields { get; } = Array.AsReadOnly(CompareFields.ToArray());

    /// <summary>The actions that <see cref="IDriver.Step"/> accepts, without <c>init</c>.</summary>
    public IReadOnlyList<string> KnownActions { get; } = Array.AsReadOnly(KnownActions.ToArray());
}
