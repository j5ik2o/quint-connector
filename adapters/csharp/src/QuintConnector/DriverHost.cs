using System.Diagnostics.CodeAnalysis;

namespace QuintConnector;

/// <summary>Runs a driver process that the <c>quint-connector</c> program starts.</summary>
public static class DriverHost
{
    /// <summary>
    /// Answers the requests of the core and then exits the process. Call it first in <c>Main</c>. From this call
    /// on, standard output goes to standard error, and standard input is empty.
    /// </summary>
    /// <param name="config">The comparison scope and the actions.</param>
    /// <param name="init">
    /// Creates a new driver with a new implementation from the picks of state 0. The library calls it at the start
    /// of every trace, after it disposed the driver of the previous trace.
    /// </param>
    [DoesNotReturn]
    public static void Run(DriverConfig config, Func<Picks, IDriver> init)
    {
        ArgumentNullException.ThrowIfNull(config);
        ArgumentNullException.ThrowIfNull(init);

        int exitCode;
        try
        {
            var (input, output) = StandardStreams.Claim();
            exitCode = new RequestLoop(config, init, Console.Error).Run(input, output);
        }
        catch (Exception e)
        {
            Console.Error.WriteLine(e);
            exitCode = 1;
        }

        // Returning would leave the exit code to the caller, and a foreground thread of the implementation
        // would keep the process alive.
        Environment.Exit(exitCode);
    }
}
