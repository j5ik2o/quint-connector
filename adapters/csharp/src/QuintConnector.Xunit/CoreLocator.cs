using System.Runtime.InteropServices;

namespace QuintConnector.Xunit;

/// <summary>The place where the program was found.</summary>
internal enum CoreSource
{
    Setting,
    Variable,
    Package,
    Path,
}

internal sealed record Core(string Path, CoreSource Source);

/// <summary>Finds the <c>quint-connector</c> program.</summary>
internal static class CoreLocator
{
    public const string Variable = "QUINT_CONNECTOR_CLI";

    private const string HowToFix =
        "Install it with\n"
        + "  cargo install --git https://github.com/j5ik2o/quint-connector quint-connector-cli\n"
        + $"and put it on PATH, or set the environment variable {Variable} or ReplayOptions.CliPath to its path.";

    public static string Name { get; } = OperatingSystem.IsWindows() ? "quint-connector.exe" : "quint-connector";

    /// <summary>The directory in the package, for example <c>linux-x64</c>.</summary>
    public static string Platform { get; } =
        (OperatingSystem.IsWindows() ? "win" : OperatingSystem.IsMacOS() ? "osx" : "linux")
        + "-" + RuntimeInformation.OSArchitecture.ToString().ToLowerInvariant();

    /// <summary>A setting that names no program is an error. It never falls back to the next place.</summary>
    /// <remarks>
    /// The packaged program comes before <c>PATH</c>, because it always has the version of this library. A program
    /// that is installed for another project must not break or change the test.
    /// </remarks>
    public static Core Find(string? setting, Func<string, string?> environment, string outputDirectory)
    {
        if (setting is not null)
        {
            return new Core(Existing(setting, "ReplayOptions.CliPath"), CoreSource.Setting);
        }

        if (environment(Variable) is { Length: > 0 } path)
        {
            return new Core(Existing(path, $"the environment variable {Variable}"), CoreSource.Variable);
        }

        if (Packaged(outputDirectory) is { } packaged)
        {
            return new Core(packaged, CoreSource.Package);
        }

        var onPath = (environment("PATH") ?? "")
            .Split(Path.PathSeparator, StringSplitOptions.RemoveEmptyEntries)
            // Absolute, because the core starts in another directory. Windows allows quotes around an entry.
            .Select(directory => Path.GetFullPath(Path.Combine(directory.Trim('"'), Name)))
            .FirstOrDefault(File.Exists);
        return onPath is not null
            ? new Core(onPath, CoreSource.Path)
            : throw new ReplayFailedException(
                $"cannot find quint-connector on PATH, and no package has it for {Platform}. {HowToFix}");
    }

    /// <summary>
    /// The build copies the program from the package <c>QuintConnector.Cli</c>. If it builds for one platform, the
    /// program is next to the assemblies.
    /// </summary>
    private static string? Packaged(string outputDirectory)
    {
        string[] places =
        [
            Path.Combine(outputDirectory, "runtimes", Platform, "native", Name),
            Path.Combine(outputDirectory, Name),
        ];
        var program = places.FirstOrDefault(File.Exists);
        if (program is not null && !OperatingSystem.IsWindows())
        {
            // The mode is lost if the output directory comes from Windows or from a zip file.
            var mode = File.GetUnixFileMode(program);
            if (!mode.HasFlag(UnixFileMode.UserExecute))
            {
                File.SetUnixFileMode(program, mode | UnixFileMode.UserExecute);
            }
        }

        return program;
    }

    private static string Existing(string path, string source)
    {
        var fullPath = Path.GetFullPath(path, AppContext.BaseDirectory);
        return File.Exists(fullPath)
            ? fullPath
            : throw new ReplayFailedException($"{source} names {fullPath}, which does not exist. {HowToFix}");
    }
}
