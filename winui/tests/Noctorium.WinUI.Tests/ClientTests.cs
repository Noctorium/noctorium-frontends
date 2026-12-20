// The connection against a stand-in for Noctorium on this computer: it hears the parts, sends commands with ids, and
// connects again when the connection drops.

using System;
using System.Collections.Concurrent;
using System.Net;
using System.Net.Sockets;
using System.Net.WebSockets;
using System.Text;
using System.Text.Json.Nodes;
using System.Threading;
using System.Threading.Tasks;
using Noctorium.WinUI;
using Xunit;

public class ClientTests
{
    private static int FreePort()
    {
        var probe = new TcpListener(IPAddress.Loopback, 0);
        probe.Start();
        var port = ((IPEndPoint)probe.LocalEndpoint).Port;
        probe.Stop();
        return port;
    }

    private static async Task<WebSocket> Accept(HttpListener server)
    {
        var context = await server.GetContextAsync();
        Assert.Equal("/api/live", context.Request.Url!.AbsolutePath);
        Assert.Equal("k", context.Request.QueryString["key"]);
        return (await context.AcceptWebSocketAsync(null)).WebSocket;
    }

    private static Task Say(WebSocket socket, string text) =>
        socket.SendAsync(new ArraySegment<byte>(Encoding.UTF8.GetBytes(text)), WebSocketMessageType.Text, true, CancellationToken.None);

    private static async Task<JsonNode> Hear(WebSocket socket)
    {
        var buffer = new byte[8192];
        using var timeout = new CancellationTokenSource(TimeSpan.FromSeconds(10));
        var got = await socket.ReceiveAsync(new ArraySegment<byte>(buffer), timeout.Token);
        return JsonNode.Parse(Encoding.UTF8.GetString(buffer, 0, got.Count))!;
    }

    [Fact]
    public async Task ItHearsPartsSendsCommandsAndComesBack()
    {
        var port = FreePort();
        using var server = new HttpListener();
        server.Prefixes.Add($"http://localhost:{port}/");
        server.Start();
        var heard = new BlockingCollection<News>();
        using var client = new Client(Engine.Live($"http://localhost:{port}/?key=k"), heard.Add);

        var socket = await Accept(server);
        await Say(socket, """{"kind":"part","name":"queue","data":{"tracks":[{"key":"a","title":"A"}],"currentIndex":0}}""");
        Assert.True(heard.TryTake(out var news, TimeSpan.FromSeconds(10)));
        Assert.Equal("queue", Assert.IsType<News.Part>(news).Name);

        client.Send("seek", new { positionMs = 1000L });
        client.Send("toggle");
        var first = await Hear(socket);
        Assert.Equal("command", (string)first["kind"]!);
        Assert.Equal(1, (long)first["id"]!);
        Assert.Equal("seek", (string)first["command"]!["type"]!);
        Assert.Equal(1000, (long)first["command"]!["positionMs"]!);
        Assert.Equal("toggle", (string)(await Hear(socket))["command"]!["type"]!);

        // Dropped: it says so, and is back within a few seconds.
        socket.Abort();
        Assert.True(heard.TryTake(out var lost, TimeSpan.FromSeconds(10)));
        Assert.IsType<News.Lost>(lost);
        var again = await Accept(server).WaitAsync(TimeSpan.FromSeconds(10));
        await Say(again, """{"kind":"notice","text":"Hi","tone":"normal"}""");
        Assert.True(heard.TryTake(out var hi, TimeSpan.FromSeconds(10)));
        Assert.Equal(new News.Notice("Hi", false), hi);
    }

    [Fact]
    public void OnlyThisComputer() =>
        Assert.Throws<EngineException>(() => new Client(new Uri("ws://192.168.1.4:7320/api/live?key=k"), _ => { }));
}
