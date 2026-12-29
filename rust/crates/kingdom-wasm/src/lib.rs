//! 王國建造者 web 薄殼：JS 只送命令、讀 JSON 投影。規則全在 kingdom-core。

use std::cell::RefCell;
use kingdom_core::game::KingdomGame;
use kingdom_core::hex::AxialCoord;
use kingdom_core::terrain::Location;
use kingdom_core::types::{BotDifficulty, GameOptions, PlayerConfig};

thread_local! {
    static GAME: RefCell<Option<KingdomGame>> = const { RefCell::new(None) };
    static BUFFER: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn set_buffer(text: String) -> u32 {
    BUFFER.with(|b| {
        let mut b = b.borrow_mut();
        *b = text.into_bytes();
        b.len() as u32
    })
}
fn now_ms(lo: u32, hi: u32) -> Option<u64> {
    let v = (u64::from(hi) << 32) | u64::from(lo);
    (v != 0).then_some(v)
}

/// 開局：seed、Bot 數（1-3）、難度（0 easy/1 medium/2 hard）、started_ms lo/hi。
#[no_mangle]
pub extern "C" fn kingdom_new(seed: u32, bots: u32, difficulty: u32, lo: u32, hi: u32) {
    let diff = match difficulty {
        0 => BotDifficulty::Easy,
        2 => BotDifficulty::Hard,
        _ => BotDifficulty::Medium,
    };
    let mut configs = vec![PlayerConfig::human("Wang")];
    for i in 0..bots.clamp(1, 3) {
        configs.push(PlayerConfig::bot(&format!("Bot {}", i + 1), diff));
    }
    GAME.with(|g| {
        *g.borrow_mut() = Some(KingdomGame::new(
            u64::from(seed), configs, GameOptions::default(), now_ms(lo, hi),
        ));
    });
}

/// 命令 kind：0 投影、1 抽卡、2 放置(q,r)、3 結束回合(ended lo/hi)、4 Bot 回合(lo/hi)、
/// 5 啟用磚(loc 索引)、6 磚放置(q,r)、7 磚移動來源(q,r)、8 磚移動(q,r)、9 取消磚、
/// 10 undo、11 GameRecord JSON、12 上傳佇列 JSON。回投影長度，內容經 kingdom_buffer_ptr 讀。
#[no_mangle]
pub extern "C" fn kingdom_command(kind: u32, a: i32, b: i32) -> u32 {
    GAME.with(|g| {
        let mut g = g.borrow_mut();
        let Some(game) = g.as_mut() else { return set_buffer("null".into()) };
        let coord = AxialCoord::new(a, b);
        let text = match kind {
            1 => { let _ = game.draw_terrain_card(); game.projection_json() }
            2 => { let _ = game.place_settlement(coord); game.projection_json() }
            3 => { let _ = game.end_turn(now_ms(a as u32, b as u32)); game.projection_json() }
            4 => { let _ = game.bot_turn(now_ms(a as u32, b as u32)); game.projection_json() }
            5 => {
                let locs = [Location::Farm, Location::Harbor, Location::Oasis, Location::Tower,
                    Location::Paddock, Location::Barn, Location::Oracle, Location::Tavern];
                if let Some(loc) = locs.get(a as usize) {
                    match game.activate_tile(*loc) {
                        Ok(targets) => {
                            let list: Vec<String> = targets.iter().map(|c| format!("[{},{}]", c.q, c.r)).collect();
                            format!("{{\"targets\":[{}],\"state\":{}}}", list.join(","), game.projection_json())
                        }
                        Err(_) => game.projection_json(),
                    }
                } else { game.projection_json() }
            }
            6 => { let _ = game.apply_tile_placement(coord); game.projection_json() }
            7 => {
                match game.select_tile_move_source(coord) {
                    Ok(dests) => {
                        let list: Vec<String> = dests.iter().map(|c| format!("[{},{}]", c.q, c.r)).collect();
                        format!("{{\"targets\":[{}],\"state\":{}}}", list.join(","), game.projection_json())
                    }
                    Err(_) => game.projection_json(),
                }
            }
            8 => { let _ = game.apply_tile_move(coord); game.projection_json() }
            9 => { game.cancel_tile(); game.projection_json() }
            10 => { let _ = game.undo(); game.projection_json() }
            11 => game.record_json(),
            12 => game.queue_json(),
            _ => game.projection_json(),
        };
        set_buffer(text)
    })
}

#[no_mangle]
pub extern "C" fn kingdom_buffer_ptr() -> *const u8 {
    BUFFER.with(|b| b.borrow().as_ptr())
}
