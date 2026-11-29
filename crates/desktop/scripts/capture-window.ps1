param(
    [Parameter(Mandatory = $true)][int]$ProcessId,
    [Parameter(Mandatory = $true)][string]$OutFile,
    [int]$WindowIndex = 0
)

$ErrorActionPreference = "Stop"

Add-Type -AssemblyName System.Drawing

Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;

public static class WinCapture
{
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumWindowsProc lpEnumFunc, IntPtr lParam);
    public delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint lpdwProcessId);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowTextW(IntPtr hWnd, StringBuilder text, int count);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hWnd, IntPtr hdcBlt, uint nFlags);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);

    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int Left, Top, Right, Bottom; }

    public static List<IntPtr> WindowsForProcess(uint pid)
    {
        var result = new List<IntPtr>();
        EnumWindows((hWnd, lParam) =>
        {
            uint windowPid;
            GetWindowThreadProcessId(hWnd, out windowPid);
            if (windowPid == pid && IsWindowVisible(hWnd))
            {
                result.Add(hWnd);
            }
            return true;
        }, IntPtr.Zero);
        return result;
    }

    public static string Title(IntPtr hWnd)
    {
        var sb = new StringBuilder(512);
        GetWindowTextW(hWnd, sb, sb.Capacity);
        return sb.ToString();
    }

    public static void Capture(IntPtr hWnd, string path)
    {
        ShowWindow(hWnd, 9);
        SetForegroundWindow(hWnd);
        System.Threading.Thread.Sleep(300);
        RECT rect;
        GetWindowRect(hWnd, out rect);
        int width = Math.Max(rect.Right - rect.Left, 1);
        int height = Math.Max(rect.Bottom - rect.Top, 1);
        using (var bitmap = new System.Drawing.Bitmap(width, height))
        using (var graphics = System.Drawing.Graphics.FromImage(bitmap))
        {
            IntPtr hdc = graphics.GetHdc();
            PrintWindow(hWnd, hdc, 2);
            graphics.ReleaseHdc(hdc);
            bitmap.Save(path, System.Drawing.Imaging.ImageFormat.Png);
        }
    }
}
'@

$windows = [WinCapture]::WindowsForProcess([uint32]$ProcessId)
if ($windows.Count -eq 0) {
    throw "进程 $ProcessId 没有可见窗口"
}

Write-Host "[capture] 找到 $($windows.Count) 个窗口："
for ($i = 0; $i -lt $windows.Count; $i++) {
    Write-Host ("  [{0}] hwnd=0x{1:X} title='{2}'" -f $i, $windows[$i].ToInt64(), [WinCapture]::Title($windows[$i]))
}

$target = $windows[$WindowIndex]
[WinCapture]::Capture($target, $OutFile)
Write-Host "[capture] 已保存：$OutFile"
