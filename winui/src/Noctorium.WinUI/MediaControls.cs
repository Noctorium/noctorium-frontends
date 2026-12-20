// Windows' own media controls for the song playing: the overlay the volume and media keys bring up, the lock screen,
// and the media keys themselves. The engine plays the sound, not the web view, so Windows would otherwise know nothing.

using System;
using Windows.Media;
using Windows.Media.Playback;
using Windows.Storage.Streams;

namespace Noctorium.WinUI;

public sealed class MediaControls : IDisposable
{
    // A player that never plays: in a desktop app, the way to the system's transport controls.
    private readonly MediaPlayer player = new();
    private readonly SystemMediaTransportControls controls;
    private string? shown;

    /// <summary>Raised with the engine's command for a button or key: toggle, next, previous or stop.</summary>
    public event Action<string>? Pressed;

    public MediaControls()
    {
        player.CommandManager.IsEnabled = false;
        controls = player.SystemMediaTransportControls;
        controls.IsEnabled = true;
        controls.IsPlayEnabled = controls.IsPauseEnabled = controls.IsNextEnabled = controls.IsPreviousEnabled = controls.IsStopEnabled = true;
        controls.PlaybackStatus = MediaPlaybackStatus.Closed;
        controls.ButtonPressed += (_, e) =>
        {
            var command = e.Button switch
            {
                SystemMediaTransportControlsButton.Play or SystemMediaTransportControlsButton.Pause => "toggle",
                SystemMediaTransportControlsButton.Next => "next",
                SystemMediaTransportControlsButton.Previous => "previous",
                SystemMediaTransportControlsButton.Stop => "stop",
                _ => null,
            };
            if (command is not null) Pressed?.Invoke(command);
        };
    }

    /// <summary>What the engine says is playing; a null title is nothing.</summary>
    public void Show(string? status, string? title, string? artist, string? album, Uri? artwork)
    {
        controls.PlaybackStatus = title is null ? MediaPlaybackStatus.Closed
            : status == "playing" ? MediaPlaybackStatus.Playing
            : status == "resolving" ? MediaPlaybackStatus.Changing
            : MediaPlaybackStatus.Paused;
        var key = $"{title}\n{artist}\n{album}\n{artwork}";
        if (key == shown) return;
        shown = key;
        var display = controls.DisplayUpdater;
        display.ClearAll();
        if (title is not null)
        {
            display.Type = MediaPlaybackType.Music;
            display.MusicProperties.Title = title;
            display.MusicProperties.Artist = artist ?? "";
            display.MusicProperties.AlbumTitle = album ?? "";
            display.Thumbnail = artwork is null ? null : RandomAccessStreamReference.CreateFromUri(artwork);
        }
        display.Update();
    }

    public void Dispose() => player.Dispose();
}
