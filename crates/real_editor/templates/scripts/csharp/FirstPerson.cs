// Looks through the eyes of the player. The mouse, a finger or the right stick
// turns the view. Click to catch the mouse, press Escape to let it go.
public class FirstPerson : View
{
    public string target = "Player";
    public float eyeHeight = 0.7f; // above the middle of the player
    public float turn = 0; // degrees to the left at the start
    public float lookSpeed = 1; // 2 turns twice as fast

    const float Smallest = 0.001f; // a scale of zero would break what belongs to the body
    float tilt;
    bool free;

    public override bool Looks => true;

    public override void Update(float dt)
    {
        var player = Find(target);
        if (player == null)
            return;
        // Nobody sees their own body from the inside.
        player.Children[0].Scale = Vector.One * (active ? Smallest : 1);
        if (!active)
            return;

        if (Input.KeyPressed("escape"))
            free = true;
        else if (Input.MousePressed("left") && !Ui.Hovered())
            free = false;
        Input.LockMouse(!free);

        // Degrees. X is right, Y is up.
        var look = Actions.Vector("Look") * lookSpeed;
        turn -= look.X;
        tilt = Math.Clamp(tilt + look.Y, -85, 85);

        Entity.Position = player.Position + Vector.Up * eyeHeight;
        Entity.Rotation = new Vector(tilt, turn, 0);
    }
}
