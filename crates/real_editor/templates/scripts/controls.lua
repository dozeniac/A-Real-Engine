-- What a finger on the game means. Keys, gamepads and buttons on the screen are actions,
-- which you find and change in the editor under Input.
local Controls = {}

-- With a finger that turns the view, there is a button on the screen for it instead.
local function finger_counts(name)
	local button = find(name)
	return input.touch() and not (button and button.visible)
end

-- True while the player does something such as shooting, by the name of its action.
function Controls.fire(name)
	return actions.held(finger_counts(name) and "Tap" or name)
end

-- True in the frame in which the player puts a block, and in which they take one away.
-- A tap on the game puts one, or takes it while the button for that is held.
function Controls.build(build, take_away)
	if not finger_counts(build) then
		return actions.pressed(build), actions.pressed(take_away)
	end
	local tap, take = actions.pressed("Tap"), actions.held(take_away)
	return tap and not take, tap and take
end

return Controls
