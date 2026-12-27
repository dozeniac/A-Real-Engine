-- One of the players. It only knows actions such as "Jump": which key, button or finger that
-- is, everyone chooses for themselves.
local Player = {
	player = 1, -- whose actions move this figure
	walk = 5, -- meters per second
	sprint = 8.5,
	jump = 8.5,
	reach = 1.5, -- how far away crates can be hit, in meters
	strength = 13, -- of a hit
}

function Player:start()
	self.home = self.entity.position
	self.body = self.entity.children[1]
	self.ahead = vec(0, 0, -1)
	-- From now on `on_perform` is called for these, but only for this player.
	self.entity:hear_action("Jump", self.player)
	self.entity:hear_action("Attack", self.player)
end

function Player:on_perform(action)
	if action == "Attack" then
		self:hit()
	else
		-- The next physics step jumps.
		self.jump_asked = true
	end
end

function Player:hit()
	self.body.children[1]:play_over("Wave", { part = "Arm right", speed = 3, loop = false, fade = 0.05 })
	local place = self.entity.position + self.ahead * self.reach * 0.7
	local hits = 0
	for _, other in ipairs(physics.overlap(self.reach, place, { ignore = self.entity })) do
		if other:script("crate") then
			hits = hits + 1
			other:send("hit_by", self.player)
			other:push((self.ahead + vec(0, 0.35, 0)) * self.strength)
		end
	end
	if hits > 0 then
		audio.play("hit", { variation = 0.2 })
		particles.play("dust", place, { scale = 0.6 })
	else
		audio.play("jump", { variation = 0.1, volume = 0.3 })
	end
end

function Player:fixed_update()
	local entity = self.entity
	local want = actions.vector("Move", self.player)
	local camera = find("Camera")
	local forward, right = camera.forward, camera.right
	forward.y, right.y = 0, 0
	local way = right:normalized() * want.x + forward:normalized() * want.y
	local speed = actions.held("Sprint", self.player) and self.sprint or self.walk
	local up = entity.velocity.y
	if self.jump_asked and entity.grounded then
		up = self.jump
		audio.play("jump", { variation = 0.1 })
	end
	self.jump_asked = false
	entity.velocity = vec(way.x * speed, up, way.z * speed)
	if way:length() > 0.1 then
		self.ahead = way:normalized()
		self.body:look_at(entity.position + way)
	end
	if entity.position.y < -12 then
		entity:teleport(self.home + vec(0, 3, 0))
	end
end

return Player
