// What a finger on the game means. Keys, gamepads and buttons on the screen are actions,
// which you find and change in the editor under Input.
public static class Controls
{
    // With a finger that turns the view, there is a button on the screen for it instead.
    static bool FingerCounts(string name) => Input.Touch() && Find(name) is not { Visible: true };

    // True while the player does something such as shooting, by the name of its action.
    public static bool Fire(string name) => Actions.Held(FingerCounts(name) ? "Tap" : name);

    // True in the frame in which the player puts a block, and in which they take one away.
    // A tap on the game puts one, or takes it while the button for that is held.
    public static (bool Put, bool Take) Build(string build, string takeAway)
    {
        if (!FingerCounts(build))
            return (Actions.Pressed(build), Actions.Pressed(takeAway));
        var (tap, take) = (Actions.Pressed("Tap"), Actions.Held(takeAway));
        return (tap && !take, tap && take);
    }
}
