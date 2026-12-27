// What a finger on the game means. Keys, gamepads and buttons on the screen are actions,
// which you find and change in the editor under Input.

// With a finger that turns the view, there is a button on the screen for it instead.
function fingerCounts(name: string): boolean {
	return input.touch() && !find(name)?.visible;
}

export const Controls = {
	// True while the player does something such as shooting, by the name of its action.
	fire(name: string): boolean {
		return actions.held(fingerCounts(name) ? "Tap" : name);
	},

	// True in the frame in which the player puts a block, and in which they take one away.
	// A tap on the game puts one, or takes it while the button for that is held.
	build(build: string, takeAway: string) {
		if (!fingerCounts(build)) {
			return { put: actions.pressed(build), take: actions.pressed(takeAway) };
		}
		const tap = actions.pressed("Tap");
		const take = actions.held(takeAway);
		return { put: tap && !take, take: tap && take };
	},
};
