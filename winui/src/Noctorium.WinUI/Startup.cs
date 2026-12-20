// What Noctorium WinUI keeps between runs, in the registry under the current user: whether it starts with Windows, and
// whether closing the window keeps it in the tray.

using System;
using Microsoft.Win32;

namespace Noctorium.WinUI;

public static class Startup
{
    /// <summary>The argument Windows starts it with at sign-in: into the tray, without the window.</summary>
    public const string TrayArgument = "--tray";

    private const string RunKey = @"Software\Microsoft\Windows\CurrentVersion\Run";
    private const string RunName = "Noctorium WinUI";
    private const string OwnKey = @"Software\Noctorium\WinUI";

    /// <summary>The command Windows runs at sign-in for <paramref name="program"/>.</summary>
    public static string LoginCommand(string program) => $"\"{program}\" {TrayArgument}";

    public static bool LaunchAtLogin
    {
        get
        {
            using var run = Registry.CurrentUser.OpenSubKey(RunKey);
            return run?.GetValue(RunName) is string command && command == LoginCommand(Environment.ProcessPath ?? "");
        }
        set
        {
            using var run = Registry.CurrentUser.CreateSubKey(RunKey);
            if (value) run.SetValue(RunName, LoginCommand(Environment.ProcessPath ?? ""));
            else run.DeleteValue(RunName, throwOnMissingValue: false);
        }
    }

    /// <summary>Whether closing the window leaves Noctorium playing in the tray. On unless turned off.</summary>
    public static bool CloseToTray
    {
        get
        {
            using var own = Registry.CurrentUser.OpenSubKey(OwnKey);
            return own?.GetValue("CloseToTray") is not int value || value != 0;
        }
        set
        {
            using var own = Registry.CurrentUser.CreateSubKey(OwnKey);
            own.SetValue("CloseToTray", value ? 1 : 0, RegistryValueKind.DWord);
        }
    }
}
