-- One figure. All computers have it, and only that of its player moves it.
local Player = {
	walk = 5, -- meters per second
	sprint = 8,
	jump = 8.5,
	strength = 9, -- of a push
}

function Player:start()
	self.ahead = vec(0, 0, -1)
	self.entity:hear_action("Jump")
	self.entity:hear_action("Attack")
end

function Player:on_perform(action)
	if not self.entity.is_mine or find("Pause").visible then
		return
	end
	if action == "Jump" then
		-- The next physics step jumps.
		self.jump_asked = true
	elseif net.is_host() then
		self:push(self.ahead)
	else
		-- Crates belong to the host, so the host pushes them.
		self.entity:net_send("push", self.ahead)
	end
end

function Player:on_net_message(name, value)
	if name == "push" then
		self:push(value)
	end
end

function Player:push(ahead)
	local place = self.entity.position + ahead
	for _, other in ipairs(physics.overlap(1.3, place, { ignore = self.entity })) do
		if other.name == "Crate" then
			other:push((ahead + vec(0, 0.4, 0)) * self.strength)
		end
	end
end

function Player:update()
	local shirt = self.entity:shared("shirt")
	if shirt and not self.dressed then
		self.dressed = true
		self.entity.children[1]:set("Figure", { shirt = shirt, hat_color = shirt })
	end
end

function Player:fixed_update()
	local entity = self.entity
	if not entity.is_mine then
		return
	end
	local want = find("Pause").visible and vec() or actions.vector("Move")
	local camera = find("Camera")
	local forward, right = camera.forward, camera.right
	forward.y, right.y = 0, 0
	local way = right:normalized() * want.x + forward:normalized() * want.y
	local speed = actions.held("Sprint") and self.sprint or self.walk
	local up = entity.velocity.y
	if self.jump_asked and entity.grounded then
		up = self.jump
		audio.play("jump", { variation = 0.1 })
	end
	self.jump_asked = false
	entity.velocity = vec(way.x * speed, up, way.z * speed)
	if way:length() > 0.1 then
		self.ahead = way:normalized()
		entity:look_at(entity.position + self.ahead)
	end
	if entity.position.y < -12 then
		entity:teleport(vec(0, 4, 0))
	end
end

return Player
