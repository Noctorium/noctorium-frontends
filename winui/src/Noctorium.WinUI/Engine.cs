// Noctorium WinUI 3 is a front-end. Noctorium -- the desktop app, which is the engine: every service, sign-in, the
// queue, the player -- opens it from Settings › Front end and hands it the address of the player's page it serves on
// this computer, with its key, in NOCTORIUM_ADDRESS. This draws Noctorium's screens natively and steers it over that
// page's connection, /api/live (see Client.cs).

using System;
using System.Web;

namespace Noctorium.WinUI;

public static class Engine
{
    /// <summary>What the window says when it was not opened by Noctorium.</summary>
    public const string NotFromNoctorium = "Open this front end from Noctorium: Settings › Front end.";

    /// <summary>
    /// Where Noctorium's page is: <paramref name="given"/> (NOCTORIUM_ADDRESS), and only one on this computer, the only
    /// kind it hands out.
    /// </summary>
    public static string Address(string? given)
    {
        var address = given?.Trim() ?? "";
        if (!Uri.TryCreate(address, UriKind.Absolute, out var uri) || uri.Scheme != "http" || !uri.IsLoopback || uri.UserInfo.Length > 0)
            throw new EngineException(NotFromNoctorium);
        return address;
    }

    /// <summary>The page's key, from its address' <c>key</c> query parameter.</summary>
    public static string Key(string address) => HttpUtility.ParseQueryString(new Uri(address).Query)["key"] ?? "";

    /// <summary>The page's connection: http://127.0.0.1:7320/?key=k → ws://127.0.0.1:7320/api/live?key=k.</summary>
    public static Uri Live(string address)
    {
        var page = new Uri(address);
        return new UriBuilder("ws", page.Host, page.Port, "/api/live") { Query = "key=" + Uri.EscapeDataString(Key(address)) }.Uri;
    }

    /// <summary>A cover through Noctorium: GET /api/cover?url=…&amp;key=…, for web artwork only; anything else is no cover.</summary>
    public static Uri? Cover(string address, string? artwork)
    {
        if (string.IsNullOrEmpty(artwork) || !Uri.TryCreate(artwork, UriKind.Absolute, out var art) || art.Scheme is not ("http" or "https"))
            return null;
        var page = new Uri(address);
        var query = $"url={Uri.EscapeDataString(artwork)}&key={Uri.EscapeDataString(Key(address))}";
        return new UriBuilder("http", page.Host, page.Port, "/api/cover") { Query = query }.Uri;
    }
}

public sealed class EngineException(string message) : Exception(message);
