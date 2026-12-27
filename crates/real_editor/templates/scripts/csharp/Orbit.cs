// Stays behind the player and turns around them with the mouse, a finger or
// the right stick. Click to catch the mouse, press Escape to let it go.
public class Orbit : View
{
    public string target = "Player";
    public float distance = 7; // meters
    public float height = 1; // looks at a place this far above the middle of the player
    public float turn = 0; // degrees around the player at the start
    public float tilt = 20; // degrees above the player at the start
    public float lookSpeed = 1; // 2 turns twice as fast

    const float Radians = MathF.PI / 180; // in one degree
    bool free;

    public override bool Looks => true;

    public override void Update(float dt)
    {
        var player = Find(target);
        if (!active || player == null)
            return;
        if (Input.KeyPressed("escape"))
            free = true;
        else if (Input.MousePressed("left") && !Ui.Hovered())
            free = false;
        Input.LockMouse(!free);

        // Degrees. X is right, Y is up.
        var look = Actions.Vector("Look") * lookSpeed;
        turn -= look.X;
        tilt = Math.Clamp(tilt - look.Y, -10, 80);

        var (around, up) = (turn * Radians, tilt * Radians);
        var flat = MathF.Cos(up);
        var away = new Vector(MathF.Sin(around) * flat, MathF.Sin(up), MathF.Cos(around) * flat);
        var middle = player.Position + Vector.Up * height;
        // Never behind a wall: comes closer if something is in the way.
        var hit = Physics.Raycast(middle, away, distance, player);
        Entity.Position = middle + away * (hit != null ? MathF.Max(hit.Distance - 0.3f, 0.5f) : distance);
        Entity.LookAt(middle);
    }
}
