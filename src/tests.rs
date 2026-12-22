use super::*;
use crate::filter::{Direction, Kind, Sort};
use rusqlite::Connection;
use std::fs;

fn schema(c: &Connection) {
    c.execute_batch("
        CREATE TABLE message(guid TEXT, date INTEGER, is_from_me INTEGER DEFAULT 1,
            is_sent INTEGER DEFAULT 1,is_finished INTEGER DEFAULT 1,error INTEGER DEFAULT 0,
            is_system_message INTEGER DEFAULT 0,is_service_message INTEGER DEFAULT 0,
            item_type INTEGER DEFAULT 0,associated_message_type INTEGER DEFAULT 0,
            date_retracted INTEGER DEFAULT 0,cache_has_attachments INTEGER DEFAULT 0);
        CREATE TABLE chat(display_name TEXT,chat_identifier TEXT);
        CREATE TABLE chat_message_join(message_id INTEGER,chat_id INTEGER);
        CREATE TABLE attachment(guid TEXT,total_bytes INTEGER,mime_type TEXT,uti TEXT,
            transfer_name TEXT,ck_record_id TEXT,hide_attachment INTEGER DEFAULT 0);
        CREATE TABLE message_attachment_join(message_id INTEGER,attachment_id INTEGER);
        CREATE TABLE chat_recoverable_message_join(message_id INTEGER);
        CREATE TABLE recoverable_message_part(message_id INTEGER);
        CREATE TABLE deleted_messages(guid TEXT);
        CREATE TABLE sync_deleted_messages(guid TEXT);
        CREATE TABLE sync_deleted_attachments(guid TEXT);
        INSERT INTO chat VALUES ('Test','abc'),('Second','xyz');
        WITH RECURSIVE seq(id) AS (SELECT 1 UNION ALL SELECT id+1 FROM seq WHERE id < 18)
        INSERT INTO message(guid,date) SELECT printf('12345678-0000-0000-0000-%012d',id),700000000000000000 FROM seq;
        INSERT INTO chat_message_join SELECT rowid,1 FROM message WHERE rowid<>7;
        UPDATE message SET is_from_me=0,is_sent=0 WHERE rowid=2;
        UPDATE message SET is_sent=0 WHERE rowid=3;
        UPDATE message SET error=4 WHERE rowid=4;
        UPDATE message SET associated_message_type=2001 WHERE rowid=5;
        UPDATE message SET date_retracted=1 WHERE rowid=6;
        INSERT INTO chat_recoverable_message_join VALUES (8);
        INSERT INTO recoverable_message_part VALUES (9);
        INSERT INTO deleted_messages SELECT guid FROM message WHERE rowid=10;
        INSERT INTO sync_deleted_messages SELECT guid FROM message WHERE rowid=11;
        UPDATE message SET is_system_message=1 WHERE rowid=12;
        INSERT INTO chat_message_join VALUES (13,2);
        UPDATE message SET guid='invalid?address=abc' WHERE rowid=14;
        UPDATE message SET cache_has_attachments=1 WHERE rowid IN (1,15,16,17);
        UPDATE message SET date=700000000 WHERE rowid=18;
        INSERT INTO attachment VALUES
          ('a',8000000,'video/mp4','','clip.mp4','cloud',0),
          ('b',5000000,'image/jpeg','','pic.jpg',NULL,0),
          ('c',6000000,'audio/wav','','hidden','c',1),
          ('d',9000000,'video/mp4','','trash','d',0);
        INSERT INTO message_attachment_join VALUES (1,1),(1,2),(1,1),(1,3),(15,3),(16,4);
        INSERT INTO sync_deleted_attachments VALUES ('d');
    ").unwrap();
}

#[cfg(unix)]
#[test]
fn access_denied_has_a_distinct_recoverable_error() -> Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    let path = std::env::temp_dir().join(format!("bubblesift-denied-{}.db", std::process::id()));
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o000)
        .open(&path)?;
    let result = Store::open(&path, false);
    fs::remove_file(path)?;
    let denied = result.err().expect("unreadable index");
    assert_eq!(
        denied.downcast_ref::<io::Error>().unwrap().kind(),
        io::ErrorKind::PermissionDenied
    );
    assert!(denied.to_string().contains("folder access"));
    Ok(())
}

#[test]
fn live_reader_separates_directions_and_excludes_unsafe_rows() -> Result<()> {
    let dir = std::env::temp_dir().join(format!(
        "bubblesift-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    ));
    fs::create_dir(&dir)?;
    let path = dir.join("fixture.db");
    let missing = Store::open(&path, false).err().expect("missing database");
    assert_eq!(
        missing.downcast_ref::<io::Error>().unwrap().kind(),
        io::ErrorKind::NotFound
    );
    assert!(!path.exists());
    let writer = Connection::open(&path)?;
    let unsupported = Store::open(&path, false)?.read(None).unwrap_err();
    assert!(unsupported.downcast_ref::<io::Error>().is_none());
    schema(&writer);
    let initial = fs::read(&path)?;
    let db = Store::open(&path, false)?;
    let data = db.read(None)?;
    assert_eq!(data.iter().map(|m| m.id).collect::<Vec<_>>(), [1, 2, 18]);
    assert_eq!(data[0].when, data[2].when);
    assert!(data[0].label.is_empty() && data[0].files[0].name.is_empty());
    assert_eq!(data[0].files.len(), 2);
    assert_eq!(Filter::default().apply(&data)?.bytes, 13_000_000);
    let named = Store::open(&path, true)?.read(None)?;
    assert_eq!(&named[0].label, "Test");
    assert_eq!(named[0].files[0].name, "clip.mp4");
    for (direction, expected) in [
        (Direction::Sent, vec![1, 18]),
        (Direction::Received, vec![2]),
        (Direction::Both, vec![1, 2, 18]),
    ] {
        let filter = Filter {
            kind: Kind::All,
            direction,
            ..Default::default()
        };
        let ids = filter
            .apply(&data)?
            .hits
            .iter()
            .map(|h| data[h.index].id)
            .collect::<Vec<_>>();
        let mut ids = ids;
        ids.sort();
        assert_eq!(ids, expected);
    }
    assert_eq!(fs::read(&path)?, initial);
    assert!(db.current(&data[0])?);
    writer.execute("UPDATE message SET is_from_me=0 WHERE rowid=1", [])?;
    assert!(!db.current(&data[0])?);
    #[cfg(feature = "desktop")]
    {
        let mut lib = Library {
            db: Store::open(&path, false)?,
            messages: data,
        };
        let selected = [1, 2].into_iter().collect();
        assert!(review::group(&lib, &selected).is_err()); // direction changed
        writer.execute("UPDATE message SET is_from_me=1 WHERE rowid=1", [])?;
        assert!(review::group(&lib, &selected).is_err()); // 18 shares the minute
        assert_eq!(
            review::group(&lib, &[1, 2, 18].into_iter().collect())?.len(),
            3
        );
        assert!(review::group(&lib, &[1, 88].into_iter().collect()).is_err());
        assert!(review::group(&lib, &[1].into_iter().collect()).is_err());
        writer.execute("UPDATE message SET date=date+60 WHERE rowid=18", [])?;
        lib.messages = lib.db.read(None)?;
        assert_eq!(review::group(&lib, &selected)?.len(), 2);
        lib.messages[1].chat += 1;
        assert!(review::group(&lib, &selected).is_err());
        assert_eq!(lib.db.read(None)?.len(), 3);
    }
    drop(db);
    drop(writer);
    fs::remove_file(path)?;
    fs::remove_dir(dir)?;
    Ok(())
}

#[test]
fn date_cutoffs_and_sort() -> Result<()> {
    let items = sample();
    let f = Filter {
        since: Some("2021-08-16".parse()?),
        before: Some("2022-05-04".parse()?),
        ..Filter::default()
    };
    let hits = f.apply(&items)?.hits;
    assert_eq!(hits.len(), 1);
    assert_eq!(items[hits[0].index].id, 2);
    assert!(
        Filter {
            before: f.since,
            ..f
        }
        .apply(&items)
        .is_err()
    );
    assert_eq!(
        Filter {
            sort: Sort::Oldest,
            ..Filter::default()
        }
        .apply(&items)?
        .hits[0]
            .index,
        5
    );
    assert_eq!(
        Filter {
            sort: Sort::Newest,
            ..Filter::default()
        }
        .apply(&items)?
        .hits[0]
            .index,
        2
    );
    Ok(())
}

#[test]
fn filters_do_not_double_count_or_include_unmatched_album_items() -> Result<()> {
    let mut items = sample();
    let other = items[5].files[0].clone();
    items[0].files.push(other);
    let f = Filter {
        kind: Kind::Photo,
        min_mb: 16.,
        ..Filter::default()
    };
    let a = f.apply(&items)?;
    assert_eq!((a.hits.len(), a.count, a.bytes), (2, 1, 16_000_000));
    assert_eq!(a.hits[0].bytes, 16_000_000);
    assert_eq!(
        Filter {
            min_mb: 16.1,
            ..f.clone()
        }
        .apply(&items)?
        .count,
        0
    );
    assert_eq!(Filter { chat: Some(2), ..f }.apply(&items)?.hits.len(), 1);
    let v = Filter {
        kind: Kind::Video,
        cloud: true,
        ..Default::default()
    };
    assert_eq!(v.apply(&items)?.count, 2);
    assert_eq!(
        Filter {
            kind: Kind::Plain,
            ..Default::default()
        }
        .apply(&items)?
        .hits
        .len(),
        1
    );
    Ok(())
}
#[test]
fn invalid_inputs_and_links_are_rejected() {
    assert!(
        Filter {
            min_mb: f64::NAN,
            ..Default::default()
        }
        .validate()
        .is_err()
    );
    assert!(
        Filter {
            min_mb: -1.,
            ..Default::default()
        }
        .validate()
        .is_err()
    );
    assert!(Options::try_parse_from(["bubblesift", "--before", "2025-02-29"]).is_err());
    let mut m = sample().remove(0);
    assert!(review::link(&m).is_err());
    m.guid = "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa".into();
    assert_eq!(
        review::link(&m).unwrap(),
        "sms://open?message-guid=aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa"
    );
    m.guid = "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa&body=unsafe".into();
    assert!(review::link(&m).is_err());
    assert!(!store::uuid("------------------------------------"));
    assert_eq!(Kind::classify("", "public.jpeg"), Kind::Photo);
}

use crate::store::File;
fn sample() -> Vec<Message> {
    let samples = [
        (
            "2022-05-04",
            "Alpine Club",
            "ridge-walk.mov",
            Kind::Video,
            832,
        ),
        ("2021-08-16", "Studio", "first-cut.mp4", Kind::Video, 462),
        ("2024-06-20", "Alex", "concert.mov", Kind::Video, 311),
        ("2020-12-24", "Family", "winter.zip", Kind::File, 176),
        ("2023-08-03", "Studio", "interview.m4a", Kind::Audio, 89),
        ("2019-02-16", "Family", "lakeside.heic", Kind::Photo, 16),
        ("2022-12-14", "Alpine Club", "map.pdf", Kind::File, 12),
        ("2023-11-02", "Alex", "garden.heic", Kind::Photo, 8),
        ("2024-01-01", "Family", "", Kind::Plain, 0),
    ];
    samples
        .into_iter()
        .enumerate()
        .map(|(i, (date, chat, name, kind, mb))| {
            let id = i as i64 + 1;
            Message {
                id,
                guid: String::new(),
                sent: true,
                when: chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")
                    .unwrap()
                    .and_hms_opt(9 + i as u32, 13, 0)
                    .unwrap(),
                chat: match chat {
                    "Family" => 1,
                    "Alpine Club" => 2,
                    "Studio" => 3,
                    _ => 4,
                },
                label: chat.into(),
                files: if mb == 0 {
                    vec![]
                } else {
                    vec![File {
                        id,
                        kind,
                        name: name.into(),
                        size: mb * 1_000_000,
                        cloud: i % 3 != 1,
                    }]
                },
            }
        })
        .collect()
}
