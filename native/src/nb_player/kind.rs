//! What kind of player an entity is, by its class: a NextBot player, which GMod's
//! `player.CreateNextBot` makes (and `player.CreateNextBot2` through it), or not. Nothing in
//! GMod's Lua tells one from an engine bot (`.workbench/experiments/gmod-nextbot-players`);
//! `engine.IsNextBotPlayer` answers by this.

/// Whether an entity whose vtable is `vtable` is a `NextBotPlayer<CGMOD_Player>`, whose primary
/// vtable is `player_vtable`. An engine bot and a human are a plain `CGMOD_Player`, and null is
/// no entity.
pub fn is_next_bot_player(vtable: usize, player_vtable: usize) -> bool {
    vtable != 0 && vtable == player_vtable
}

#[cfg(test)]
mod tests {
    use super::is_next_bot_player;
    use crate::memory::image::ServerBinary;
    use crate::memory::layout::{BOT_CLASS, GMOD_PLAYER_CLASS, PLAYER_CLASS};

    #[test]
    fn test_is_next_bot_player_by_its_vtable() {
        assert!(is_next_bot_player(0x10, 0x10));
        assert!(!is_next_bot_player(0x20, 0x10));
        assert!(!is_next_bot_player(0, 0x10), "null is no entity");
    }

    /// GMod's `player.CreateNextBot` makes a `NextBotPlayer<CGMOD_Player>`; an engine bot and a
    /// human are a plain `CGMOD_Player`; a CLuaNextBot is no player. The server's own binary
    /// gives each its own primary vtable, so the check tells them apart.
    #[test]
    fn test_is_next_bot_player_tells_the_classes_apart_in_the_servers_binary() {
        let Some(binary) = ServerBinary::find() else {
            return;
        };
        let image = binary.image();
        let primary = |class: &str| {
            let tables = image.vtables(class).unwrap();
            assert_eq!(tables[0].1, 0, "{class}'s first vtable is its primary one");
            tables[0].0
        };
        let next_bot_player = primary(PLAYER_CLASS);
        assert!(is_next_bot_player(next_bot_player, next_bot_player));
        assert!(!is_next_bot_player(
            primary(GMOD_PLAYER_CLASS),
            next_bot_player
        ));
        assert!(!is_next_bot_player(primary(BOT_CLASS), next_bot_player));
    }
}
