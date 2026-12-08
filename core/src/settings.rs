//! The settings, kept in the library's database as one JSON value per setting, by the name the UI knows it by. A
//! setting not stored, or stored with a value this version cannot read, takes its default.

use rusqlite::{Connection, params};
use serde_json::{Map, Value};

use crate::error::{Error, Result};
use crate::model::{Settings, SettingsPatch};

pub(crate) fn load(connection: &Connection) -> Result<Settings> {
    let mut statement = connection.prepare_cached("select key, value from setting")?;
    let stored: Vec<(String, String)> = statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut values = defaults();
    for (key, text) in stored {
        let Ok(value) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        if !values.contains_key(&key) {
            continue;
        }
        let mut trial = values.clone();
        trial.insert(key, value);
        if serde_json::from_value::<Settings>(Value::Object(trial.clone())).is_ok() {
            values = trial;
        }
    }
    serde_json::from_value(Value::Object(values)).map_err(|error| Error::Other(error.to_string()))
}

/// Stores what the patch sets and returns all the settings.
pub(crate) fn update(connection: &Connection, patch: &SettingsPatch) -> Result<Settings> {
    if let Some(size) = patch.thumbnail_size
        && !(1..=5).contains(&size)
    {
        return Err(Error::Invalid(format!("thumbnail size {size}: it is 1 to 5")));
    }
    if let Some(seconds) = patch.slideshow_seconds
        && !(1..=60).contains(&seconds)
    {
        return Err(Error::Invalid(format!("slideshow seconds {seconds}: they are 1 to 60")));
    }
    if let Some(volume) = patch.video_volume
        && volume > 100
    {
        return Err(Error::Invalid(format!("video volume {volume}: it is 0 to 100")));
    }
    if let Some(searches) = &patch.recent_searches
        && (searches.len() > 10 || searches.iter().any(|search| search.len() > 500))
    {
        return Err(Error::Invalid(
            "recent searches: at most 10, of at most 500 bytes".into(),
        ));
    }
    let Value::Object(changes) = serde_json::to_value(patch).map_err(|error| Error::Other(error.to_string()))? else {
        return Err(Error::Other("a settings patch is an object".into()));
    };
    let transaction = connection.unchecked_transaction()?;
    {
        let mut statement = transaction.prepare_cached(
            "insert into setting (key, value) values (?1, ?2) on conflict (key) do update set value = excluded.value",
        )?;
        for (key, value) in changes {
            if !value.is_null() {
                statement.execute(params![key, value.to_string()])?;
            }
        }
    }
    transaction.commit()?;
    load(connection)
}

fn defaults() -> Map<String, Value> {
    match serde_json::to_value(Settings::default()) {
        Ok(Value::Object(values)) => values,
        _ => Map::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{Db, Kind};
    use crate::model::{
        ClickPreset, ClickSettings, DragKey, DragMode, GroupBy, HoldAction, OutMode, SortField, TileClick, TouchHold,
        WhileSelected,
    };

    #[test]
    fn defaults_until_changed() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(dir.path().join("library.sqlite"), Kind::Library).unwrap();
        let connection = db.get().unwrap();
        assert_eq!(load(&connection).unwrap(), Settings::default());
        let patch = SettingsPatch {
            theme: Some("midnight".into()),
            sort: Some(SortField::Name),
            folder_albums: Some(false),
            ..SettingsPatch::default()
        };
        let settings = update(&connection, &patch).unwrap();
        assert_eq!(settings.theme, "midnight");
        assert_eq!(settings.sort, SortField::Name);
        assert!(!settings.folder_albums);
        assert_eq!(settings.accent, "blue");
        assert_eq!(load(&connection).unwrap(), settings);
    }

    #[test]
    fn a_value_it_cannot_read_takes_the_default() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(dir.path().join("library.sqlite"), Kind::Library).unwrap();
        let connection = db.get().unwrap();
        connection
            .execute("insert into setting (key, value) values ('sort', '\"color\"')", [])
            .unwrap();
        connection
            .execute("insert into setting (key, value) values ('accent', '\"teal\"')", [])
            .unwrap();
        connection
            .execute("insert into setting (key, value) values ('unknown', '1')", [])
            .unwrap();
        let settings = load(&connection).unwrap();
        assert_eq!(settings.sort, SortField::Taken);
        assert_eq!(settings.accent, "teal");
    }

    #[test]
    fn groups_by_day_until_months_are_chosen() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(dir.path().join("library.sqlite"), Kind::Library).unwrap();
        let connection = db.get().unwrap();
        assert_eq!(load(&connection).unwrap().group_by, GroupBy::Day);
        let patch = SettingsPatch {
            group_by: Some(GroupBy::Month),
            ..SettingsPatch::default()
        };
        assert_eq!(update(&connection, &patch).unwrap().group_by, GroupBy::Month);
        assert_eq!(load(&connection).unwrap().group_by, GroupBy::Month);
        connection
            .execute("update setting set value = '\"week\"' where key = 'groupBy'", [])
            .unwrap();
        assert_eq!(load(&connection).unwrap().group_by, GroupBy::Day);
    }

    #[test]
    fn keeps_the_clicks_and_goes_back_to_explorer_for_clicks_it_cannot_read() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(dir.path().join("library.sqlite"), Kind::Library).unwrap();
        let connection = db.get().unwrap();
        let explorer = ClickSettings::default();
        assert_eq!(load(&connection).unwrap().clicks, explorer);
        assert_eq!(
            (explorer.photo_click, explorer.press_and_hold, explorer.drag),
            (TileClick::Select, HoldAction::Nothing, DragMode::Move)
        );
        let phone = ClickSettings {
            preset: ClickPreset::Phone,
            photo_click: TileClick::Open,
            file_click: TileClick::Open,
            folder_click: TileClick::Open,
            while_selected: WhileSelected::Add,
            press_and_hold: HoldAction::Select,
            tap: TileClick::Open,
            touch_hold: TouchHold::Select,
            ..ClickSettings::default()
        };
        let patch = SettingsPatch {
            clicks: Some(phone.clone()),
            ..SettingsPatch::default()
        };
        assert_eq!(update(&connection, &patch).unwrap().clicks, phone);
        assert_eq!(load(&connection).unwrap().clicks, phone);

        // A choice missing takes its default; one this version does not know takes them all back to Explorer.
        connection
            .execute(
                "update setting set value = '{\"preset\":\"own\",\"tap\":\"open\"}' where key = 'clicks'",
                [],
            )
            .unwrap();
        let clicks = load(&connection).unwrap().clicks;
        assert_eq!(
            (clicks.preset, clicks.tap, clicks.drag),
            (ClickPreset::Own, TileClick::Open, DragMode::Move)
        );
        // Dragging into Explorer and the key that changes a drag, which came later, too.
        assert_eq!(
            (clicks.to_explorer, clicks.drag_key),
            (OutMode::Move, DragKey::CtrlShift)
        );
        connection
            .execute(
                "update setting set value = '{\"preset\":\"own\",\"toExplorer\":\"move\",\"dragKey\":\"alt\"}' \
                 where key = 'clicks'",
                [],
            )
            .unwrap();
        let clicks = load(&connection).unwrap().clicks;
        assert_eq!((clicks.to_explorer, clicks.drag_key), (OutMode::Move, DragKey::Alt));
        connection
            .execute(
                "update setting set value = '{\"preset\":\"own\",\"drag\":\"link\"}' where key = 'clicks'",
                [],
            )
            .unwrap();
        assert_eq!(load(&connection).unwrap().clicks, explorer);
    }

    #[test]
    fn refuses_a_thumbnail_size_out_of_range() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(dir.path().join("library.sqlite"), Kind::Library).unwrap();
        let connection = db.get().unwrap();
        let patch = SettingsPatch {
            thumbnail_size: Some(9),
            ..SettingsPatch::default()
        };
        assert!(matches!(update(&connection, &patch), Err(Error::Invalid(_))));
    }

    #[test]
    fn keeps_the_videos_volume_and_refuses_one_beyond_100() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(dir.path().join("library.sqlite"), Kind::Library).unwrap();
        let connection = db.get().unwrap();
        let settings = load(&connection).unwrap();
        assert_eq!((settings.video_volume, settings.video_muted), (100, false));
        let patch = SettingsPatch {
            video_volume: Some(40),
            video_muted: Some(true),
            ..SettingsPatch::default()
        };
        update(&connection, &patch).unwrap();
        let settings = load(&connection).unwrap();
        assert_eq!((settings.video_volume, settings.video_muted), (40, true));
        let patch = SettingsPatch {
            video_volume: Some(101),
            ..SettingsPatch::default()
        };
        assert!(matches!(update(&connection, &patch), Err(Error::Invalid(_))));
    }

    #[test]
    fn keeps_the_slideshow_choices_and_refuses_seconds_out_of_range() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(dir.path().join("library.sqlite"), Kind::Library).unwrap();
        let connection = db.get().unwrap();
        let settings = load(&connection).unwrap();
        assert_eq!((settings.slideshow_seconds, settings.slideshow_shuffle), (5, false));

        let patch = SettingsPatch {
            slideshow_seconds: Some(10),
            slideshow_shuffle: Some(true),
            ..SettingsPatch::default()
        };
        let settings = update(&connection, &patch).unwrap();
        assert_eq!((settings.slideshow_seconds, settings.slideshow_shuffle), (10, true));
        let settings = load(&connection).unwrap();
        assert_eq!((settings.slideshow_seconds, settings.slideshow_shuffle), (10, true));

        for seconds in [0, 61] {
            let patch = SettingsPatch {
                slideshow_seconds: Some(seconds),
                ..SettingsPatch::default()
            };
            assert!(matches!(update(&connection, &patch), Err(Error::Invalid(_))));
        }
    }
}
