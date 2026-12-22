using System.Collections.Concurrent;
using System.Reflection;
using System.Text.RegularExpressions;

namespace QuintConnector.Xunit;

/// <summary>Rejects a program of another version (<c>spec/sidecar-protocol.md</c> §7.1).</summary>
internal static partial class CoreVersion
{
    private static readonly ConcurrentDictionary<string, bool> s_accepted = new();

    /// <summary>The build can add <c>+</c> and the commit to the version.</summary>
    public static string Library { get; } = typeof(CoreVersion).Assembly
        .GetCustomAttribute<AssemblyInformationalVersionAttribute>()!.InformationalVersion.Split('+')[0];

    /// <summary>Asks each program only once.</summary>
    public static async Task Require(Core core, CancellationToken cancellation)
    {
        if (!s_accepted.ContainsKey(core.Path))
        {
            Require(core, await CoreProcess.Run(core.Path, ["--version"], cancellation), Library);
            s_accepted[core.Path] = true;
        }
    }

    public static void Require(Core core, CoreResult result, string library)
    {
        var line = Line().Match(result.Output);
        var known = result.ExitCode == 0 && line.Success;
        if (known && line.Groups[1].Value == library)
        {
            return;
        }

        var found = known
            ? $"has version {line.Groups[1].Value}"
            : "does not report a version that this library knows";
        var (source, fix) = core.Source switch
        {
            CoreSource.Setting => (
                "ReplayOptions.CliPath",
                $"Remove it to use the packaged program, or name a program of version {library}."),
            CoreSource.Variable => (
                $"the environment variable {CoreLocator.Variable}",
                $"Unset it to use the packaged program, or name a program of version {library}."),
            CoreSource.Package => (
                "the package QuintConnector.Cli",
                $"Use version {library} of QuintConnector.Cli in the test project."),
            _ => (
                "PATH",
                $"Install version {library} of the program, or use the version of QuintConnector.Xunit that is the "
                + "version of the program."),
        };
        throw new ReplayFailedException(
            $"{core.Path} {found}, but QuintConnector.Xunit has version {library}. Both must have the same version. "
            + $"The program comes from {source}. {fix}");
    }

    [GeneratedRegex(@"\Aquint-connector (\S+) \(Quint \S+\)\r?\n?\z")]
    private static partial Regex Line();
}
