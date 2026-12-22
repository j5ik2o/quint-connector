using System.ComponentModel;
using System.Runtime.InteropServices;
using Microsoft.Win32.SafeHandles;

namespace QuintConnector;

/// <summary>
/// Takes the protocol streams away from the rest of the process. <see cref="Console.SetOut"/> alone does not cover
/// <see cref="Console.OpenStandardOutput()"/>, native code, and child processes, which use the handles.
/// </summary>
internal static class StandardStreams
{
    public static (Stream Input, Stream Output) Claim()
    {
        // On Unix, these streams own duplicates of the descriptors 0 and 1. On Windows, they keep the handles.
        var input = Console.OpenStandardInput();
        var output = Console.OpenStandardOutput();
        if (OperatingSystem.IsWindows())
        {
            Windows.Redirect();
        }
        else
        {
            Unix.Redirect();
        }

        Console.SetIn(TextReader.Null);
        Console.SetOut(Console.Error);
        return (input, output);
    }

    private static void Check(bool succeeded)
    {
        if (!succeeded)
        {
            throw new Win32Exception(Marshal.GetLastPInvokeError(), "cannot redirect the standard streams");
        }
    }

    private static class Unix
    {
        public static void Redirect()
        {
            using var nothing = File.OpenHandle("/dev/null");
            Check(dup2((int)nothing.DangerousGetHandle(), 0) >= 0);
            Check(dup2(2, 1) >= 0);
        }

        [DllImport("libc", SetLastError = true)]
        private static extern int dup2(int from, int to);
    }

    /// <remarks>
    /// The C runtime keeps its own copy of the handle, so a native <c>printf</c> still reaches standard output
    /// on Windows. The core reads it as a malformed reply, so the replay fails.
    /// </remarks>
    private static class Windows
    {
        private const int StdInput = -10;
        private const int StdOutput = -11;
        private const int StdError = -12;
        private const int HandleFlagInherit = 1;

        // Child processes inherit this handle, so it must stay open.
        private static SafeFileHandle? s_nothing;

        public static void Redirect()
        {
            Check(SetHandleInformation(GetStdHandle(StdInput), HandleFlagInherit, 0));
            Check(SetHandleInformation(GetStdHandle(StdOutput), HandleFlagInherit, 0));
            s_nothing = File.OpenHandle(@"\\.\NUL", share: FileShare.ReadWrite | FileShare.Inheritable);
            Check(SetStdHandle(StdInput, s_nothing.DangerousGetHandle()));
            Check(SetStdHandle(StdOutput, GetStdHandle(StdError)));
        }

        [DllImport("kernel32", SetLastError = true)]
        private static extern nint GetStdHandle(int stream);

        [DllImport("kernel32", SetLastError = true)]
        private static extern bool SetStdHandle(int stream, nint handle);

        [DllImport("kernel32", SetLastError = true)]
        private static extern bool SetHandleInformation(nint handle, int mask, int flags);
    }
}
