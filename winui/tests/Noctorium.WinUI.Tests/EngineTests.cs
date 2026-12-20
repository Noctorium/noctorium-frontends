using Noctorium.WinUI;
using Xunit;

public class EngineTests
{
    [Fact]
    public void ThePageIsTheOneNoctoriumHandsOver() =>
        Assert.Equal("http://127.0.0.1:7320/?key=abc", Engine.Address("http://127.0.0.1:7320/?key=abc"));

    [Theory]
    [InlineData(null)]
    [InlineData("")]
    [InlineData("nonsense")]
    [InlineData("http://192.168.1.4:7320/?key=abc")]
    [InlineData("https://example.com/")]
    [InlineData("http://user@127.0.0.1:7320/")]
    public void OpenedAnyOtherWayItSaysWhereToOpenItFrom(string? given) =>
        Assert.Equal(Engine.NotFromNoctorium, Assert.Throws<EngineException>(() => Engine.Address(given)).Message);
}
public class AddressTests
{
    private const string Page = "http://127.0.0.1:7320/?key=a%2Bb";

    [Fact]
    public void TheConnectionIsThePagesLiveWithItsKey() =>
        Assert.Equal("ws://127.0.0.1:7320/api/live?key=a%2Bb", Engine.Live(Page).AbsoluteUri);

    [Fact]
    public void CoversComeThroughNoctorium() =>
        Assert.Equal("http://127.0.0.1:7320/api/cover?url=https%3A%2F%2Fi.ytimg.com%2Fvi%2Fx%2Fhq.jpg%3Fa%3D1&key=a%2Bb",
            Engine.Cover(Page, "https://i.ytimg.com/vi/x/hq.jpg?a=1")!.AbsoluteUri);

    [Theory]
    [InlineData(null)]
    [InlineData("")]
    [InlineData("file:///C:/Windows/win.ini")]
    [InlineData("data:image/png;base64,AAAA")]
    public void OnlyWebArtworkIsACover(string? artwork) => Assert.Null(Engine.Cover(Page, artwork));
}
