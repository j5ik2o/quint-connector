namespace QuintConnector.Xunit;

/// <summary>Finds the <c>quint-connector</c> program.</summary>
internal static class CoreLocator
{
    public const string Variable = "QUINT_CONNECTOR_CLI";

    private const string HowToFix =
        "Install it with\n"
        + "  cargo install --git https://github.com/j5ik2o/quint-connector quint-connector-cli\n"
        + $"and put it on PATH, or set the environment variable {Variable} or ReplayOptions.CliPath to its path.";

    /// <summary>A setting that names no program is an error. It never falls back to the next place.</summary>
    public static string Find(string? setting, Func<string, string?> environment)
    {
        if (setting is not null)
        {
            return Existing(setting, "ReplayOptions.CliPath");
        }

        if (environment(Variable) is { Length: > 0 } path)
        {
            return Existing(path, $"the environment variable {Variable}");
        }

        var name = OperatingSystem.IsWindows() ? "quint-connector.exe" : "quint-connector";
        return (environment("PATH") ?? "")
            .Split(Path.PathSeparator, StringSplitOptions.RemoveEmptyEntries)
            // Absolute, because the core starts in another directory. Windows allows quotes around an entry.
            .Select(directory => Path.GetFullPath(Path.Combine(directory.Trim('"'), name)))
            .FirstOrDefault(File.Exists)
            ?? throw new ReplayFailedException($"cannot find quint-connector. {HowToFix}");
    }

    private static string Existing(string path, string source)
    {
        var fullPath = Path.GetFullPath(path, AppContext.BaseDirectory);
        return File.Exists(fullPath)
            ? fullPath
            : throw new ReplayFailedException($"{source} names {fullPath}, which does not exist. {HowToFix}");
    }
}
