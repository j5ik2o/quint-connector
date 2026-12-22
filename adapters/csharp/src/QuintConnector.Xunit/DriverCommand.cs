using System.Reflection;
using System.Runtime.InteropServices;

namespace QuintConnector.Xunit;

/// <summary>How the core starts the driver process.</summary>
public sealed class DriverCommand
{
    private readonly string[] _command;

    /// <summary>Starts any program. Each argument arrives as it is given here, also one with spaces.</summary>
    /// <param name="program">A path, or a name that is on <c>PATH</c>.</param>
    /// <param name="arguments">The arguments of the program.</param>
    public DriverCommand(string program, params string[] arguments)
    {
        ArgumentException.ThrowIfNullOrEmpty(program);
        ArgumentNullException.ThrowIfNull(arguments);
        _command = [program, .. arguments];
    }

    /// <summary>
    /// Starts the console program that contains a type, for example the driver class. The test project needs a
    /// project reference to that program.
    /// </summary>
    /// <typeparam name="T">Any public type of the driver program.</typeparam>
    /// <param name="arguments">The arguments of the driver program.</param>
    public static DriverCommand For<T>(params string[] arguments)
    {
        var assembly = typeof(T).Assembly;
        if (assembly.EntryPoint is null || assembly == Assembly.GetEntryAssembly())
        {
            throw new ArgumentException(
                $"{typeof(T)} is in {assembly.GetName().Name}, which is not a driver program. Put the driver into a "
                + "console project of its own (<OutputType>Exe</OutputType>) that calls DriverHost.Run, and reference "
                + "that project from the test project.");
        }

        return new DriverCommand(DotnetHost(), [assembly.Location, .. arguments]);
    }

    /// <summary>The command in the syntax of <c>--driver-cmd</c> (<c>spec/sidecar-protocol.md</c> §7).</summary>
    public override string ToString() => string.Join(' ', _command.Select(Quote));

    // There is no escape character. Quoted parts that touch form one argument, so "..." holds everything except a
    // double quote, and '"' holds that.
    private static string Quote(string argument) =>
        $"\"{argument.Replace("\"", "\"'\"'\"", StringComparison.Ordinal)}\"";

    /// <summary>The host of the running tests, so that <c>dotnet</c> need not be on <c>PATH</c>.</summary>
    private static string DotnetHost()
    {
        var name = OperatingSystem.IsWindows() ? "dotnet.exe" : "dotnet";
        // <root>/shared/Microsoft.NETCore.App/<version>/
        var host = Path.GetFullPath(Path.Combine(RuntimeEnvironment.GetRuntimeDirectory(), "..", "..", "..", name));
        return File.Exists(host) ? host : name;
    }
}
