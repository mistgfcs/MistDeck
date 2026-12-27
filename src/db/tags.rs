use anyhow::Result;
use rusqlite::{OptionalExtension, params};

use crate::model::{Tag, TagGroup};

use super::{Database, now_unix_secs};

impl Database {
    pub fn list_tags(&self) -> Result<Vec<Tag>> {
        let mut stmt = self.conn.prepare(
            "SELECT t.id, t.name, t.color, t.group_id, COUNT(it.image_id) AS image_count
             FROM tags t
             LEFT JOIN image_tags it ON it.tag_id = t.id
             GROUP BY t.id
             ORDER BY image_count DESC, t.name COLLATE NOCASE",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(Tag {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    color: r.get(2)?,
                    group_id: r.get(3)?,
                    image_count: r.get::<_, i64>(4)?.max(0) as usize,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn list_tag_groups(&self) -> Result<Vec<TagGroup>> {
        let mut stmt = self.conn.prepare(
            "SELECT tg.id, tg.name, tg.sort_order, COUNT(t.id) AS tag_count
             FROM tag_groups tg
             LEFT JOIN tags t ON t.group_id = tg.id
             GROUP BY tg.id
             ORDER BY tg.sort_order, tg.name COLLATE NOCASE",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(TagGroup {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    sort_order: r.get(2)?,
                    tag_count: r.get::<_, i64>(3)?.max(0) as usize,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn create_tag_group(&self, name: &str) -> Result<i64> {
        let trimmed = name.trim();
        anyhow::ensure!(!trimmed.is_empty(), "タググループ名が空です");
        let next_order: i64 = self
            .conn
            .query_row("SELECT COALESCE(MIN(sort_order), 0) - 1 FROM tag_groups", [], |r| {
                r.get(0)
            })?;
        self.conn.execute(
            "INSERT INTO tag_groups (name, sort_order, created_at) VALUES (?1, ?2, ?3)",
            params![trimmed, next_order, now_unix_secs()],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn delete_tag_group(&self, id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM tag_groups WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn set_tag_group(&self, tag_id: i64, group_id: Option<i64>) -> Result<()> {
        self.conn.execute(
            "UPDATE tags SET group_id = ?1 WHERE id = ?2",
            params![group_id, tag_id],
        )?;
        Ok(())
    }

    pub fn get_or_create_tag(&self, name: &str) -> Result<i64> {
        let trimmed = name.trim();
        anyhow::ensure!(!trimmed.is_empty(), "タグ名が空です");
        if let Some(id) = self
            .conn
            .query_row(
                "SELECT id FROM tags WHERE name = ?1",
                params![trimmed],
                |r| r.get(0),
            )
            .optional()?
        {
            return Ok(id);
        }
        self.conn
            .execute("INSERT INTO tags (name) VALUES (?1)", params![trimmed])?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn add_tag_to_images(&mut self, image_ids: &[i64], tag_name: &str) -> Result<i64> {
        let tag_id = self.get_or_create_tag(tag_name)?;
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT OR IGNORE INTO image_tags (image_id, tag_id) VALUES (?1, ?2)",
            )?;
            for &img_id in image_ids {
                stmt.execute(params![img_id, tag_id])?;
            }
        }
        tx.commit()?;
        Ok(tag_id)
    }

    pub fn remove_tag_from_image(&self, image_id: i64, tag_id: i64) -> Result<()> {
        self.conn.execute(
            "DELETE FROM image_tags WHERE image_id = ?1 AND tag_id = ?2",
            params![image_id, tag_id],
        )?;
        Ok(())
    }

    pub fn delete_tag(&self, tag_id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM tags WHERE id = ?1", params![tag_id])?;
        Ok(())
    }
}
