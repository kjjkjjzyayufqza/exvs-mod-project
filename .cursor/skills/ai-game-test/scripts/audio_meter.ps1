param(
    [Parameter(Mandatory = $true)][int]$ProcessId,
    [double]$Seconds = 5.0,
    [int]$IntervalMs = 20
)

# Peak meter of one process's audio sessions on every active render endpoint (Windows Core Audio
# IAudioMeterInformation). Prints "measuring" when sampling starts, then one result line.
$source = @"
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;

namespace GameTestAudio
{
    [ComImport, Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IMMDeviceEnumerator
    {
        int EnumAudioEndpoints(int dataFlow, int stateMask, out IMMDeviceCollection devices);
    }

    [ComImport, Guid("0BD7A1BE-7A1A-44DB-8397-CC5392387B5E"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IMMDeviceCollection
    {
        int GetCount(out uint count);
        int Item(uint index, out IMMDevice device);
    }

    [ComImport, Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IMMDevice
    {
        int Activate(ref Guid iid, int clsCtx, IntPtr activationParams, [MarshalAs(UnmanagedType.IUnknown)] out object instance);
    }

    [ComImport, Guid("77AA99A0-1BD6-484F-8BC7-2C654C9A9B6F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IAudioSessionManager2
    {
        int GetAudioSessionControl(IntPtr sessionGuid, int flags, out IntPtr control);
        int GetSimpleAudioVolume(IntPtr sessionGuid, int flags, out IntPtr volume);
        int GetSessionEnumerator(out IAudioSessionEnumerator sessions);
    }

    [ComImport, Guid("E2F5BB11-0570-40CA-ACDD-3AA01277DEE8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IAudioSessionEnumerator
    {
        int GetCount(out int count);
        int GetSession(int index, out IAudioSessionControl2 session);
    }

    [ComImport, Guid("bfb7ff88-7239-4fc9-8fa2-07c950be9c6d"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IAudioSessionControl2
    {
        int GetState(out int state);
        int GetDisplayName(out IntPtr name);
        int SetDisplayName(string name, IntPtr context);
        int GetIconPath(out IntPtr path);
        int SetIconPath(string path, IntPtr context);
        int GetGroupingParam(out Guid grouping);
        int SetGroupingParam(ref Guid grouping, IntPtr context);
        int RegisterAudioSessionNotification(IntPtr client);
        int UnregisterAudioSessionNotification(IntPtr client);
        int GetSessionIdentifier(out IntPtr id);
        int GetSessionInstanceIdentifier(out IntPtr id);
        int GetProcessId(out uint processId);
    }

    [ComImport, Guid("C02216F6-8C67-4B5B-9D00-D008E73E0064"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IAudioMeterInformation
    {
        int GetPeakValue(out float peak);
    }

    [ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")]
    class MMDeviceEnumerator
    {
    }

    public static class Meter
    {
        const int Render = 0;
        const int Active = 1;
        const int ClsCtxAll = 23;

        static List<IAudioMeterInformation> Sessions(uint processId)
        {
            var meters = new List<IAudioMeterInformation>();
            var enumerator = (IMMDeviceEnumerator)new MMDeviceEnumerator();
            IMMDeviceCollection devices;
            Marshal.ThrowExceptionForHR(enumerator.EnumAudioEndpoints(Render, Active, out devices));
            uint deviceCount;
            Marshal.ThrowExceptionForHR(devices.GetCount(out deviceCount));
            Guid managerId = typeof(IAudioSessionManager2).GUID;
            for (uint d = 0; d < deviceCount; ++d)
            {
                IMMDevice device;
                Marshal.ThrowExceptionForHR(devices.Item(d, out device));
                object managerObject;
                if (device.Activate(ref managerId, ClsCtxAll, IntPtr.Zero, out managerObject) != 0)
                {
                    continue;
                }
                var manager = (IAudioSessionManager2)managerObject;
                IAudioSessionEnumerator sessions;
                Marshal.ThrowExceptionForHR(manager.GetSessionEnumerator(out sessions));
                int sessionCount;
                Marshal.ThrowExceptionForHR(sessions.GetCount(out sessionCount));
                for (int s = 0; s < sessionCount; ++s)
                {
                    IAudioSessionControl2 session;
                    Marshal.ThrowExceptionForHR(sessions.GetSession(s, out session));
                    uint owner;
                    Marshal.ThrowExceptionForHR(session.GetProcessId(out owner));
                    if (owner == processId)
                    {
                        meters.Add((IAudioMeterInformation)session);
                    }
                }
            }
            if (meters.Count == 0)
            {
                throw new InvalidOperationException("no audio session for process " + processId);
            }
            return meters;
        }

        public static string Measure(uint processId, double seconds, int intervalMs)
        {
            var meters = Sessions(processId);
            Console.Out.WriteLine("measuring");
            Console.Out.Flush();
            var clock = Stopwatch.StartNew();
            int samples = 0;
            double sum = 0;
            float max = 0;
            while (clock.Elapsed.TotalSeconds < seconds)
            {
                float peak = 0;
                foreach (var meter in meters)
                {
                    float value;
                    Marshal.ThrowExceptionForHR(meter.GetPeakValue(out value));
                    peak = Math.Max(peak, value);
                }
                sum += peak;
                max = Math.Max(max, peak);
                ++samples;
                System.Threading.Thread.Sleep(intervalMs);
            }
            return string.Format("audio: {0} session(s), {1} samples over {2:F1} s, mean peak {3:F4}, max peak {4:F4}",
                                 meters.Count, samples, clock.Elapsed.TotalSeconds, sum / samples, max);
        }
    }
}
"@

Add-Type -TypeDefinition $source -Language CSharp
[GameTestAudio.Meter]::Measure([uint32]$ProcessId, $Seconds, $IntervalMs)
