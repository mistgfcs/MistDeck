use std::collections::{HashMap, HashSet};
use std::path::Path;

use anyhow::Result;
use rusqlite::params;

use crate::model::{DiskFolderEntry, Folder};

use super::{Database, now_unix_secs};

impl Database {
    pub(super) fn collect_descendant_folder_ids(&self, root_id: i64) -> Result<HashSet<i64>> {
        let mut stmt = self.conn.prepare("SELECT id, parent_id FROM folders")?;
        let rows: Vec<(i64, Option<i64>)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        let mut children: HashMap<i64, Vec<i64>> = HashMap::new();
        for (id, parent_id) in rows {
            if let Some(pid) = parent_id {
                children.entry(pid).or_default().push(id);
            }
        }

        let mut result = HashSet::new();
        let mut stack = vec![root_id];
        while let Some(current) = stack.pop() {
            if result.insert(current)
                && let Some(kids) = children.get(&current)
            {
                stack.extend(kids.iter().copied());
            }
        }
        Ok(result)
    }

    pub fn list_folders(&self) -> Result<Vec<Folder>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, parent_id, sort_order
             FROM folders
             ORDER BY sort_order, name COLLATE NOCASE",
        )?;
        let raw_folders: Vec<(i64, String, Option<i64>, i64)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        let mut children_map: HashMap<i64, Vec<i64>> = HashMap::new();
        for &(id, _, parent_id, _) in &raw_folders {
            if let Some(pid) = parent_id {
                children_map.entry(pid).or_default().push(id);
            }
        }

        let mut direct_images: HashMap<i64, HashSet<i64>> = HashMap::new();
        let mut img_stmt = self
            .conn
            .prepare("SELECT folder_id, image_id FROM image_folders")?;
        let pairs = img_stmt
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        for (fid, iid) in pairs {
            direct_images.entry(fid).or_default().insert(iid);
        }

        let rows = raw_folders
            .into_iter()
            .map(|(id, name, parent_id, sort_order)| {
                let image_count = direct_images.get(&id).map_or(0, HashSet::len);
                let mut total_set: HashSet<i64> = HashSet::new();
                let mut visited: HashSet<i64> = HashSet::new();
                let mut stack = vec![id];
                while let Some(cur) = stack.pop() {
                    if !visited.insert(cur) {
                        continue;
                    }
                    if let Some(imgs) = direct_images.get(&cur) {
                        total_set.extend(imgs.iter().copied());
                    }
                    if let Some(kids) = children_map.get(&cur) {
                        stack.extend(kids.iter().copied());
                    }
                }
                Folder {
                    id,
                    name,
                    parent_id,
                    sort_order,
                    image_count,
                    total_image_count: total_set.len(),
                }
            })
            .collect();
        Ok(rows)
    }

    pub fn create_folder(&self, name: &str, parent_id: Option<i64>) -> Result<i64> {
        let trimmed = name.trim();
        anyhow::ensure!(!trimmed.is_empty(), "グループ名が空です");
        let next_order: i64 = self.conn.query_row(
            "SELECT COALESCE(MIN(sort_order), 0) - 1 FROM folders WHERE parent_id IS ?1",
            params![parent_id],
            |r| r.get(0),
        )?;
        self.conn.execute(
            "INSERT INTO folders (name, parent_id, sort_order, created_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![trimmed, parent_id, next_order, now_unix_secs()],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn rename_folder(&self, id: i64, name: &str) -> Result<()> {
        let trimmed = name.trim();
        anyhow::ensure!(!trimmed.is_empty(), "グループ名が空です");
        self.conn.execute(
            "UPDATE folders SET name = ?1 WHERE id = ?2",
            params![trimmed, id],
        )?;
        Ok(())
    }

    pub fn delete_folder(&self, id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM folders WHERE id = ?1", params![id])?;
        Ok(())
    }

    /// Moves a virtual group under `new_parent_id` (or top-level when `None`)
    /// and reorders it right before `before_folder_id` (or at the end when `None`),
    /// guarding against dropping a group into itself or any of its descendants.
    pub fn move_folder_at(
        &mut self,
        folder_id: i64,
        new_parent_id: Option<i64>,
        before_folder_id: Option<i64>,
    ) -> Result<()> {
        if new_parent_id == Some(folder_id) || before_folder_id == Some(folder_id) {
            return Ok(());
        }
        if let Some(target_pid) = new_parent_id {
            let descendants = self.collect_descendant_folder_ids(folder_id)?;
            if descendants.contains(&target_pid) {
                anyhow::bail!("子孫グループの中には移動できません");
            }
        }
        let tx = self.conn.transaction()?;
        tx.execute(
            "UPDATE folders SET parent_id = ?1 WHERE id = ?2",
            params![new_parent_id, folder_id],
        )?;

        let mut siblings: Vec<i64> = {
            let mut stmt = if new_parent_id.is_some() {
                tx.prepare(
                    "SELECT id FROM folders
                     WHERE parent_id = ?1
                     ORDER BY sort_order, name COLLATE NOCASE, id",
                )?
            } else {
                tx.prepare(
                    "SELECT id FROM folders
                     WHERE parent_id IS NULL
                     ORDER BY sort_order, name COLLATE NOCASE, id",
                )?
            };
            if let Some(pid) = new_parent_id {
                stmt.query_map(params![pid], |r| r.get::<_, i64>(0))?
                    .collect::<rusqlite::Result<Vec<_>>>()?
            } else {
                stmt.query_map([], |r| r.get::<_, i64>(0))?
                    .collect::<rusqlite::Result<Vec<_>>>()?
            }
        };

        siblings.retain(|&id| id != folder_id);
        if let Some(before_id) = before_folder_id
            && let Some(pos) = siblings.iter().position(|&id| id == before_id)
        {
            siblings.insert(pos, folder_id);
        } else {
            siblings.push(folder_id);
        }

        {
            let mut upd = tx.prepare("UPDATE folders SET sort_order = ?1 WHERE id = ?2")?;
            for (idx, id) in siblings.iter().enumerate() {
                upd.execute(params![idx as i64, id])?;
            }
        }

        tx.commit()?;
        Ok(())
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn move_folder(&mut self, folder_id: i64, new_parent_id: Option<i64>) -> Result<()> {
        self.move_folder_at(folder_id, new_parent_id, None)
    }

    pub fn assign_images_to_folder(&mut self, image_ids: &[i64], folder_id: i64) -> Result<()> {
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT OR IGNORE INTO image_folders (image_id, folder_id) VALUES (?1, ?2)",
            )?;
            for &img_id in image_ids {
                stmt.execute(params![img_id, folder_id])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn remove_image_from_folder(&self, image_id: i64, folder_id: i64) -> Result<()> {
        self.conn.execute(
            "DELETE FROM image_folders WHERE image_id = ?1 AND folder_id = ?2",
            params![image_id, folder_id],
        )?;
        Ok(())
    }

    pub fn remove_images_from_folder_tree(
        &mut self,
        image_ids: &[i64],
        folder_id: i64,
    ) -> Result<()> {
        if image_ids.is_empty() {
            return Ok(());
        }
        let scope = self.collect_descendant_folder_ids(folder_id)?;
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "DELETE FROM image_folders WHERE image_id = ?1 AND folder_id = ?2",
            )?;
            for &img_id in image_ids {
                for &fid in &scope {
                    stmt.execute(params![img_id, fid])?;
                }
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn delete_folders_batch(&mut self, folder_ids: &[i64]) -> Result<()> {
        if folder_ids.is_empty() {
            return Ok(());
        }
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare("DELETE FROM folders WHERE id = ?1")?;
            for &id in folder_ids {
                stmt.execute(params![id])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn list_disk_folders(&self) -> Result<Vec<DiskFolderEntry>> {
        let mut stmt = self
            .conn
            .prepare("SELECT file_path, file_size, is_missing FROM images")?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?.max(0) as u64,
                    r.get::<_, i64>(2)? != 0,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        let mut map: HashMap<String, DiskFolderEntry> = HashMap::new();
        for (file_path, size, is_missing) in rows {
            let p = Path::new(&file_path);
            let dir_path = p
                .parent()
                .map(|d| d.to_string_lossy().to_string())
                .unwrap_or_else(|| file_path.clone());
            let key = dir_path.to_lowercase();
            let entry = map.entry(key).or_insert_with(|| {
                let display_name = Path::new(&dir_path)
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| dir_path.clone());
                DiskFolderEntry {
                    dir_path,
                    display_name,
                    image_count: 0,
                    missing_count: 0,
                    total_size: 0,
                }
            });
            entry.image_count += 1;
            if is_missing {
                entry.missing_count += 1;
            }
            entry.total_size += size;
        }

        let mut list: Vec<DiskFolderEntry> = map.into_values().collect();
        list.sort_by(|a, b| {
            b.image_count
                .cmp(&a.image_count)
                .then_with(|| a.dir_path.to_lowercase().cmp(&b.dir_path.to_lowercase()))
        });
        Ok(list)
    }

    pub fn remove_images_in_disk_folders(&mut self, dir_paths: &[String]) -> Result<usize> {
        if dir_paths.is_empty() {
            return Ok(0);
        }
        let target_keys: HashSet<String> = dir_paths
            .iter()
            .map(|d| d.trim_end_matches(['\\', '/']).to_lowercase())
            .collect();
        let rows: Vec<(i64, String)> = {
            let mut stmt = self.conn.prepare("SELECT id, file_path FROM images")?;
            let iter = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
            iter.collect::<rusqlite::Result<Vec<_>>>()?
        };
        let to_delete: Vec<i64> = rows
            .into_iter()
            .filter_map(|(id, fp)| {
                let dir = Path::new(&fp)
                    .parent()?
                    .to_string_lossy()
                    .trim_end_matches(['\\', '/'])
                    .to_lowercase();
                target_keys.contains(&dir).then_some(id)
            })
            .collect();
        let count = to_delete.len();
        if count > 0 {
            self.remove_images_from_library(&to_delete)?;
        }
        Ok(count)
    }
}
