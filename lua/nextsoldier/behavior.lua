-- NextSoldier's behaviour: the soldier port its behaviours drive the soldier through (what
-- every behaviour hears and is asked is NextBot2's: nextbot2.behavior).
local Port = core.port
module ("nextsoldier.behavior")

--- The names of the soldier port's methods, a list. `PORT` holds a soldier to them.
---@type string[]
METHODS =
{
	"Now",
	"IsAlive",
	"IsDisarmed",
	"Health",
	"MaxHealth",
	"Sit",
	"Stand",
	"IsSeated",
	"Position",
	"RangeTo",
	"DoorToOpen",
	"HasEnemy",
	"CanWalkTo",
	"MoveTo",
	"Release",
	"PassBlocker",
	"Detour",
	"WanderSpot",
	"EnemyPosition",
	"Enemy",
	"EnemyHealth",
	"CoverSpot",
	"HurtSince",
	"BlockerKind",
	"Hold",
	"FollowCart",
	"Unfollow",
	"PatrolSpot",
	"Pose",
	"Unpose",
	"Hop",
	"Repath",
	"Mark",
	"UseGadget",
	"Heal",
	"Watch",
	"FindHealthKits",
	"IsBurning",
	"CallMedic",
	"Announce",
	"LookAt",
	"Gesture",
	"Scope"
}

--- The soldier port, a `core.port` of `METHODS`: what a soldier's behaviours may ask of the soldier
--- they drive. A mode implements it over a NextBot soldier and over a bot player, and
--- `tests/fake_soldier.lua` fakes it. Part of it is still the AI war's more than the soldier's
--- (`Sit`, `Stand`, `IsSeated` and `FollowCart` for the cart, `IsDisarmed`, `UseGadget`, `Heal`,
--- `CallMedic`, `Announce`), to move out with the orders. Positions are plain `{ x, y, z }` tables.
---@class nextsoldier.behavior.PORT
---@type nextsoldier.behavior.PORT
---@field Now fun(self): number The time, in seconds.
---@field IsAlive fun(self): boolean Whether the soldier is alive.
---@field IsDisarmed fun(self): boolean Whether the soldier's side lost the round and it may not
--- attack, as in TF2's humiliation.
---@field Health fun(self): number The soldier's health.
---@field MaxHealth fun(self): number The most health the soldier can have.
---@field Sit fun(self): boolean Whether the soldier now sits on its side's cart: it is beside it
--- and a seat is free. Asking again keeps it there.
---@field Stand fun(self): nil Gets the soldier off its side's cart, beside it.
---@field IsSeated fun(self): boolean Whether the soldier sits on its side's cart.
---@field Position fun(self): table The soldier's origin, a point.
---@field RangeTo fun(self, p: table): number The distance from the soldier's origin to a point.
---@field DoorToOpen fun(self): table|nil The point to look at while the soldier approaches an
--- unlocked door, or nil for none.
---@field HasEnemy fun(self): boolean Whether the soldier has an enemy in sight, as the engine's `COND_SEE_ENEMY` says.
---@field CanWalkTo fun(self, p: table): boolean Whether nothing solid lies between the soldier and
--- a point at walking height.
---@field MoveTo fun(self, p: table, gait: string|nil): nil Sends the soldier to a point at a gait,
--- a name the hosting mode's doctrine gives (`"walk"`, `"run"`, `"panic"` or `"rush"`; `"run"`
--- where nil). Its own AI fights on the way, at `"rush"` only once it is hit. A new point retargets
--- the move.
---@field Release fun(self): nil Ends any move, handing the soldier back to its own AI, which
--- fights, takes cover or idles.
---@field PassBlocker fun(self, p: table): boolean Whether something between the soldier and a
--- point that only NPCs collide with, and players do not, was found, so the soldier may now pass
--- through it.
---@field Detour fun(self, p: table): table|nil A point the soldier can walk to beside the solid
--- entity between it and a point (a cart, a prop, never map geometry) that would stop a player too,
--- or nil for none.
---@field WanderSpot fun(self): table|nil A spot picked at random on the ground behind the
--- soldier's side's setup gates, or else near it in a straight line, or nil for none.
---@field EnemyPosition fun(self): table|nil Where the soldier's enemy is, or nil for none.
---@field Enemy fun(self): Entity|nil The soldier's enemy, or nil for none. A behaviour treats it
--- as an opaque handle, as DrGBase's queries pass them.
---@field EnemyHealth fun(self): number|nil The enemy's health as a share of its most, or nil where
--- there is none or it is dead.
---@field CoverSpot fun(self, center: table, radius: number, threat: table, exclude: table, taken: function): table|nil
--- A spot within `radius` of `center` that the threat, a position, cannot see, nearest `center`
--- first. It is not within reach of `exclude`, and not one that `taken (spot)` says another soldier
--- holds. Nil for none.
---@field HurtSince fun(self, t: number): boolean Whether the soldier has been hurt after a time.
---@field BlockerKind fun(self, ent: Entity): string|nil What an entity across the soldier's path
--- is to it: `"teammate"`, `"enemy"`, or nil for anything else (a prop, a door). The engine's path
--- follower asks the soldier's orders whether to wait for it (`IsHindrance`).
---@field Hold fun(self): nil Keeps the soldier where it is, fighting from there.
---@field FollowCart fun(self): boolean Whether the soldier now follows its side's cart, keeping
--- formation near it and fighting as it goes, as Half-Life 2's rebels follow Gordon. Asking again
--- keeps it following.
---@field Unfollow fun(self): nil Stops the soldier following the cart.
---@field PatrolSpot fun(self, center: table, radius: number): table|nil A spot picked at random on
--- the nav mesh within `radius` of `center`, or nil for none.
---@field Pose fun(self): string|nil Takes a battle stance where the soldier stands, kept until
--- `Unpose` or `MoveTo`, and answers the stance's name, or nil where it has none to take. Asking
--- again keeps the same stance.
---@field Unpose fun(self): nil Ends any pose.
---@field Hop fun(self, p: table): boolean Whether the soldier will be carried to a point, for a
--- soldier stuck. It is carried only where a player could walk from there to the point, so never
--- through a wall, door or gate, and it is moved there over a moment, running. `MoveTo` and
--- `Release` wait until it arrives.
---@field Repath fun(self): nil Plans the soldier's way to its `MoveTo` target afresh from where it
--- stands: its own path between waypoints, apart from the route.
---@field Mark fun(self, kind: string, detail: string, to: table|nil): nil Tells whoever debugs the
--- soldier that its orders stepped in on its movement: a `MARK_*` kind of the debug model, what
--- happened, and where it is sent, or nil for nowhere.
---@field UseGadget fun(self, p: table): string|nil Throws, deploys or sends the soldier's gadget
--- (a grenade, a manhack, a turret) at a point, where it has one ready and in reach, and answers
--- its name, or nil.
---@field Heal fun(self, handle: any): nil Heals a teammate, a patient's handle, with the soldier's
--- beam while it is in reach and in sight. Nil stops.
---@field Watch fun(self, p: table|nil): nil While the soldier stands with no enemy in sight, it
--- faces a point, where the threat is; nil lets it face as it will. Moving and fighting come first.
---@field FindHealthKits fun(self): table The health kits the soldier may take now, `{ pos, handle }`s.
---@field IsBurning fun(self): boolean Whether the soldier is on fire.
---@field CallMedic fun(self): nil Calls for a medic: the soldier's side's medics answer it first a
--- while, and its teammates see that it called.
---@field Announce fun(self, concept: string): nil Calls out what the soldier is doing, a
--- `nextsoldier.body.responserules` concept, where its voice has a line for it.
---@field LookAt fun(self, p: table, seconds: number, priority: boolean|nil): nil Looks at a point
--- a while, unless the soldier fights, whatever `Watch` says: a NextBot's head, a bot player's
--- eyes. `priority` keeps a bot player's eyes there over its combat aim.
---@field Gesture fun(self, occasion: string): nil Plays a `nextsoldier.body.gestures` occasion, a
--- squad leader's signals among them, where the soldier's model has it and it is not cooling down.
---@field Scope fun(self, level: number): boolean Whether the gun in the soldier's hand is at a
--- zoom or deeper (0 is unscoped), stepping its zoom toward it as its scope key would. False for a
--- gun with no scope.
PORT = Port.New ("NextSoldier soldier", METHODS)
