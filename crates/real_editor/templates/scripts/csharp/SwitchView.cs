// Changes between the two camera scripts of this object with a key or a button.
// At the start, one of them has to be active and the other one not.
public class SwitchView : Script
{

    public override void Update(float dt)
    {
        if (!Actions.Pressed("Change view"))
            return;
        foreach (var view in Entity.Scripts<View>())
            view.active = !view.active;
        // A view that turns with the mouse catches it again by itself.
        Input.LockMouse(false);
    }
}
