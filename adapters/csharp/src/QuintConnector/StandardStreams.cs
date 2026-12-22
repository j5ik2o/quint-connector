using System.ComponentModel;
using System.Runtime.InteropServices;

namespace QuintConnector;

/// <summary>
/// Takes the protocol streams away from the rest of the process. <see cref="Console.SetOut"/> alone does not cover
/// <see cref="Console.OpenStandardOutput()"/>, native code, and child processes, which use the handles.
/// </summary>
internal static class StandardStreams
{
    public static (Stream Input, Stream Output) Claim()
    {
        var streams = OperatingSystem.IsWindows() ? Windows.Claim() : Unix.Claim();
        Console.SetIn(TextReader.Null);
        Console.SetOut(Console.Error);
        return streams;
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
        public static (Stream Input, Stream Output) Claim()
        {
            // These streams own duplicates of the descriptors 0 and 1, which child processes do not inherit.
            var streams = (Console.OpenStandardInput(), Console.OpenStandardOutput());
            using var nothing = File.OpenHandle("/dev/null");
            Check(dup2((int)nothing.DangerousGetHandle(), 0) >= 0);
            Check(dup2(2, 1) >= 0);
            return streams;
        }

        [DllImport("libc", SetLastError = true)]
        private static extern int dup2(int from, int to);
    }

    private static class Windows
    {
        private const int StdInput = -10;
        private const int StdOutput = -11;
        private const int HandleFlagInherit = 1;
        private const int DuplicateSameAccess = 2;

        public static (Stream Input, Stream Output) Claim()
        {
            // The C runtime reads the standard handles when it loads, so it must load before they change.
            Check(_get_osfhandle(0) >= 0 && _get_osfhandle(1) >= 0);
            MakePrivate(StdInput);
            MakePrivate(StdOutput);
            var streams = (Console.OpenStandardInput(), Console.OpenStandardOutput());

            // This closes the original handles, which the C runtime owns.
            Check(_dup2(_open("NUL", 0), 0) == 0);
            Check(_dup2(2, 1) == 0);
            Check(SetStdHandle(StdInput, _get_osfhandle(0)));
            Check(SetStdHandle(StdOutput, _get_osfhandle(1)));
            return streams;
        }

        /// <summary>Replaces a standard handle with a duplicate that child processes do not inherit.</summary>
        private static void MakePrivate(int stream)
        {
            var original = GetStdHandle(stream);
            var process = GetCurrentProcess();
            Check(SetHandleInformation(original, HandleFlagInherit, 0));
            Check(DuplicateHandle(process, original, process, out var copy, 0, false, DuplicateSameAccess));
            Check(SetStdHandle(stream, copy));
        }

        [DllImport("kernel32", SetLastError = true)]
        private static extern nint GetStdHandle(int stream);

        [DllImport("kernel32", SetLastError = true)]
        private static extern bool SetStdHandle(int stream, nint handle);

        [DllImport("kernel32", SetLastError = true)]
        private static extern bool SetHandleInformation(nint handle, int mask, int flags);

        [DllImport("kernel32")]
        private static extern nint GetCurrentProcess();

        [DllImport("kernel32", SetLastError = true)]
        private static extern bool DuplicateHandle(
            nint fromProcess, nint handle, nint toProcess, out nint copy, int access, bool inherit, int options);

        [DllImport("ucrtbase", CallingConvention = CallingConvention.Cdecl)]
        private static extern nint _get_osfhandle(int descriptor);

        [DllImport("ucrtbase", CallingConvention = CallingConvention.Cdecl, CharSet = CharSet.Ansi)]
        private static extern int _open(string path, int flags);

        [DllImport("ucrtbase", CallingConvention = CallingConvention.Cdecl)]
        private static extern int _dup2(int from, int to);
    }
}
