-- Drifts through the room from one view to the next until somebody takes over:
-- a click, a finger or a key to walk, and Escape to let it drift again.
local View = {
	seconds = 8, -- for each view
	eye_height = 0.62, -- above the middle of the player
	mouse_speed = 0.12, -- degrees per pixel
	walking = false,
}

-- From where to where the camera moves, and what it looks at.
local VIEWS = {
	{ vec(2.45, 1.42, 2.1), vec(2.1, 1.36, 1.75), vec(-0.95, 0.72, -1.3) },
	{ vec(0.62, 0.86, 0.42), vec(0.42, 0.8, 0.62), vec(-0.42, 0.44, -0.5) },
	{ vec(0.75, 1.02, -0.35), vec(0.45, 0.98, -0.2), vec(-0.95, 0.66, -2.1) },
	{ vec(1.7, 1.5, 0.9), vec(1.35, 1.45, 0.6), vec(-2.9, 1.05, -1.15) },
	{ vec(0.5, 1.35, 0.75), vec(0.75, 1.35, 0.45), vec(3.1, 1.2, -1.0) },
}

function View:start()
	self.time = 0
	self.turn, self.tilt = 48, -7
end

function View:update(dt)
	local keys = input.direction()
	local wants = input.mouse_pressed("left") or keys.x ~= 0 or keys.y ~= 0
	if not self.walking and wants then
		self.walking = true
		local ahead = self.entity.forward
		self.turn = math.deg(math.atan(-ahead.x, -ahead.z))
		self.tilt = math.deg(math.asin(ahead.y))
	elseif self.walking and input.key_pressed("escape") then
		self.walking = false
	end
	input.lock_mouse(self.walking)
	if self.walking then
		local moved = (input.mouse_moved() + input.dragged()) * self.mouse_speed
		self.turn = self.turn - moved.x
		self.tilt = math.max(-85, math.min(85, self.tilt - moved.y))
		self.entity.position = find("Player").position + vec(0, self.eye_height, 0)
		self.entity.rotation = vec(self.tilt, self.turn, 0)
		return
	end
	self.time = self.time + dt
	local view = VIEWS[math.floor(self.time / self.seconds) % #VIEWS + 1]
	local share = (self.time % self.seconds) / self.seconds
	local place = view[1] + (view[2] - view[1]) * share
	local ahead = (view[3] - place):normalized()
	self.entity.position = place
	self.entity.rotation = vec(math.deg(math.asin(ahead.y)), math.deg(math.atan(-ahead.x, -ahead.z)), 0)
end

return View
