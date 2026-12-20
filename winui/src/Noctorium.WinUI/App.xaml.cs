// Noctorium WinUI: a front-end of Noctorium, the whole player in a WinUI 3 window, opened from Noctorium's Settings › Front end.
//
// One at a time: opening it again brings the running one's window back rather than opening a second window.

using System;
using System.Linq;
using System.Threading;
using Microsoft.UI.Xaml;

namespace Noctorium.WinUI;

public partial class App : Application
{
    private const string Name = @"Local\Noctorium.WinUI";
    private MainWindow? window;
    private Mutex? only;

    public App() => InitializeComponent();

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        only = new Mutex(true, Name, out var first);
        var wake = new EventWaitHandle(false, EventResetMode.AutoReset, Name + ".Show");
        if (!first)
        {
            // Already running: its window comes back instead.
            wake.Set();
            Exit();
            return;
        }
        window = new MainWindow();
        new Thread(() =>
        {
            while (wake.WaitOne()) window.DispatcherQueue.TryEnqueue(window.ShowWindow);
        }) { IsBackground = true, Name = "Wake" }.Start();
        // Started with Windows: into the tray, playing nothing and showing nothing until asked.
        if (!Environment.GetCommandLineArgs().Contains(Startup.TrayArgument)) window.Activate();
    }
}
