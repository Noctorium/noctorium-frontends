// Noctorium in the notification area: a click brings the window back, and its menu plays, pauses and skips, sets
// whether it starts with Windows and whether closing the window keeps it here, and quits.

using System;
using System.IO;
using System.Windows.Input;
using H.NotifyIcon;
using Microsoft.UI.Xaml.Controls;

namespace Noctorium.WinUI;

public sealed class Tray : IDisposable
{
    private readonly TaskbarIcon icon;

    /// <param name="show">Brings the window back.</param>
    /// <param name="command">Sends one of the engine's commands: toggle, next, previous.</param>
    /// <param name="quit">Stops the engine and ends the app.</param>
    public Tray(Action show, Action<string> command, Action quit)
    {
        var login = new ToggleMenuFlyoutItem { Text = "Start with Windows", IsChecked = Startup.LaunchAtLogin };
        login.Command = new Act(() => login.IsChecked = Startup.LaunchAtLogin = !Startup.LaunchAtLogin);
        var keep = new ToggleMenuFlyoutItem { Text = "Keep playing when the window is closed", IsChecked = Startup.CloseToTray };
        keep.Command = new Act(() => keep.IsChecked = Startup.CloseToTray = !Startup.CloseToTray);

        var menu = new MenuFlyout();
        menu.Items.Add(new MenuFlyoutItem { Text = "Show Noctorium", Command = new Act(show) });
        menu.Items.Add(new MenuFlyoutSeparator());
        menu.Items.Add(new MenuFlyoutItem { Text = "Play or pause", Command = new Act(() => command("toggle")) });
        menu.Items.Add(new MenuFlyoutItem { Text = "Next", Command = new Act(() => command("next")) });
        menu.Items.Add(new MenuFlyoutItem { Text = "Previous", Command = new Act(() => command("previous")) });
        menu.Items.Add(new MenuFlyoutSeparator());
        menu.Items.Add(login);
        menu.Items.Add(keep);
        menu.Items.Add(new MenuFlyoutSeparator());
        menu.Items.Add(new MenuFlyoutItem { Text = "Quit Noctorium", Command = new Act(quit) });

        icon = new TaskbarIcon
        {
            ToolTipText = "Noctorium",
            Icon = new System.Drawing.Icon(Path.Combine(AppContext.BaseDirectory, "Assets", "noctorium.ico")),
            // Windows' own menu, which looks and behaves as every other icon's there does.
            ContextMenuMode = ContextMenuMode.PopupMenu,
            ContextFlyout = menu,
            LeftClickCommand = new Act(show),
            NoLeftClickDelay = true,
        };
        icon.ForceCreate(enablesEfficiencyMode: false);
    }

    /// <summary>The picture in the tray, from an .ico file.</summary>
    public void SetIcon(string file)
    {
        var old = icon.Icon;
        icon.Icon = new System.Drawing.Icon(file);
        old?.Dispose();
    }

    /// <summary>The song playing, as the icon's tooltip.</summary>
    public void Playing(string? title, string? artist) =>
        icon.ToolTipText = title is null ? "Noctorium" : Trim($"{title} · {artist}");

    // Windows cuts a tooltip at 127 characters.
    private static string Trim(string text) => text.Length <= 120 ? text : text[..119] + "…";

    public void Dispose() => icon.Dispose();

    /// <summary>A menu item's action.</summary>
    private sealed class Act(Action run) : ICommand
    {
        public event EventHandler? CanExecuteChanged { add { } remove { } }
        public bool CanExecute(object? parameter) => true;
        public void Execute(object? parameter) => run();
    }
}
