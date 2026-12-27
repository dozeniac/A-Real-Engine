// Buttons on the screen for phones and tablets. Belongs to the object that the buttons are
// inside of. What each one does is in its component TouchControl, and under Input.
export default class Touch extends Script {
	onlyOnPhones = true; // hide the buttons until a finger is used

	update(): void {
		const fingers = input.touch();
		this.entity.visible = fingers || !this.onlyOnPhones;
		// The list of keys helps nobody who has none.
		const help = find("Help");
		if (help) help.visible = !fingers;
	}
}
