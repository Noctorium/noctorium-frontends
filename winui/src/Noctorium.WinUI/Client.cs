// The connection to Noctorium: a WebSocket to the page's /api/live on this computer, made again a second after it
// drops, for as long as this runs. Everything Noctorium says goes to `heard` on the connection's own thread; commands
// go out in order, each with its own id (WIRE.md's "To Noctorium").

using System;
using System.Net.WebSockets;
using System.Text;
using System.Text.Json.Nodes;
using System.Threading;
using System.Threading.Channels;
using System.Threading.Tasks;

namespace Noctorium.WinUI;

public sealed class Client : IDisposable
{
    private readonly Uri live;
    private readonly Action<News> heard;
    private readonly Channel<JsonObject> commands = Channel.CreateUnbounded<JsonObject>();
    private readonly CancellationTokenSource stop = new();
    private long id;

    public Client(Uri live, Action<News> heard)
    {
        // Localhost only: the address came through Engine.Address, and this checks again.
        if (!live.IsLoopback) throw new EngineException(Engine.NotFromNoctorium);
        this.live = live;
        this.heard = heard;
        _ = Task.Run(KeepAsync);
    }

    /// <summary>One of WIRE.md's commands, from <see cref="State.Command"/>. Sent once connected; dropped with the connection.</summary>
    public void Send(JsonObject command) => commands.Writer.TryWrite(command);

    public void Send(string type, object? fields = null) => Send(State.Command(type, fields));

    private async Task KeepAsync()
    {
        while (!stop.IsCancellationRequested)
        {
            using (var socket = new ClientWebSocket())
            {
                try
                {
                    await socket.ConnectAsync(live, stop.Token);
                    using var gone = CancellationTokenSource.CreateLinkedTokenSource(stop.Token);
                    var writing = WriteAsync(socket, gone.Token);
                    await ReadAsync(socket, stop.Token);
                    gone.Cancel();
                    try { await writing; } catch (OperationCanceledException) { }
                }
                catch (Exception)
                {
                    if (stop.IsCancellationRequested) return;
                }
            }
            if (stop.IsCancellationRequested) return;
            heard(new News.Lost());
            // What was asked while away is not done later, against a state it was not asked of.
            while (commands.Reader.TryRead(out _)) { }
            try { await Task.Delay(1000, stop.Token); } catch (OperationCanceledException) { return; }
        }
    }

    private async Task ReadAsync(ClientWebSocket socket, CancellationToken token)
    {
        var buffer = new byte[64 * 1024];
        var message = new System.IO.MemoryStream();
        while (socket.State == WebSocketState.Open)
        {
            var got = await socket.ReceiveAsync(new ArraySegment<byte>(buffer), token);
            if (got.MessageType == WebSocketMessageType.Close) return;
            message.Write(buffer, 0, got.Count);
            if (!got.EndOfMessage) continue;
            if (got.MessageType == WebSocketMessageType.Text && News.Read(Encoding.UTF8.GetString(message.GetBuffer(), 0, (int)message.Length)) is { } news)
                heard(news);
            message.SetLength(0);
        }
    }

    private async Task WriteAsync(ClientWebSocket socket, CancellationToken token)
    {
        await foreach (var command in commands.Reader.ReadAllAsync(token))
        {
            var text = new JsonObject { ["kind"] = "command", ["id"] = Interlocked.Increment(ref id), ["command"] = command }.ToJsonString();
            await socket.SendAsync(new ArraySegment<byte>(Encoding.UTF8.GetBytes(text)), WebSocketMessageType.Text, true, token);
        }
    }

    public void Dispose() => stop.Cancel();
}
