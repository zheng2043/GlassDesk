//! 工作台和生活页上的应用。这里只记名单：原来的快捷方式和程序都不动，从面板移除也只是划掉一行。
use crate::db::{err, Db, Result};
use rusqlite::{params, OptionalExtension};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct App {
    pub id: i64,
    pub name: String,
    /// Windows 应用列表里的编号；为空时是 App 自己存的一份快捷方式
    #[serde(skip)]
    pub listed: Option<String>,
    #[serde(skip)]
    pub link: Option<String>,
    /// 从应用列表里加的，当时指着哪个程序
    #[serde(skip)]
    pub target: Option<String>,
}

/// 一个应用是从哪里加的
pub enum From<'a> {
    /// Windows 应用列表：编号，和它指着的程序
    List(&'a str, Option<&'a str>),
    /// App 自己存的那份快捷方式
    Link(&'a str),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Group {
    pub id: i64,
    pub name: String,
    pub apps: Vec<App>,
}

fn row(r: &rusqlite::Row) -> rusqlite::Result<App> {
    Ok(App { id: r.get(0)?, name: r.get(1)?, listed: r.get(2)?, link: r.get(3)?, target: r.get(4)? })
}

impl Db {
    /// `group` 为空时是工作台上的。
    pub fn apps(&self, group: Option<i64>) -> Result<Vec<App>> {
        let mut st = self.0.prepare("SELECT id, name, listed, link, target FROM app WHERE app_group IS ?1 ORDER BY id").map_err(err)?;
        let all = st.query_map([group], row).map_err(err)?;
        all.collect::<rusqlite::Result<_>>().map_err(err)
    }

    pub fn app(&self, id: i64) -> Result<App> {
        let found = self.0.query_row("SELECT id, name, listed, link, target FROM app WHERE id = ?1", [id], row).optional().map_err(err)?;
        found.ok_or("它已经从面板移除了".into())
    }

    pub fn app_groups(&self) -> Result<Vec<Group>> {
        let mut st = self.0.prepare("SELECT id, name FROM app_group ORDER BY id").map_err(err)?;
        let all = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).map_err(err)?.collect::<rusqlite::Result<Vec<(i64, String)>>>();
        all.map_err(err)?.into_iter().map(|(id, name)| Ok(Group { id, name, apps: self.apps(Some(id))? })).collect()
    }

    /// 同一处已经有同名的，不重复添加，返回假。
    pub fn add_app(&self, group: Option<i64>, name: &str, from: From) -> Result<bool> {
        if self.has_app(group, name)? {
            return Ok(false);
        }
        let (listed, target, link) = match from {
            From::List(id, target) => (Some(id), target, None),
            From::Link(file) => (None, None, Some(file)),
        };
        self.0
            .execute("INSERT INTO app (app_group, name, listed, link, target) VALUES (?1, ?2, ?3, ?4, ?5)", params![group, name, listed, link, target])
            .map_err(err)?;
        Ok(true)
    }

    pub fn has_app(&self, group: Option<i64>, name: &str) -> Result<bool> {
        Ok(self.apps(group)?.iter().any(|a| a.name.to_lowercase() == name.to_lowercase()))
    }

    /// 返回它用的那份快捷方式，好把那份副本删掉。
    pub fn remove_app(&self, id: i64) -> Result<Option<String>> {
        let link = self.0.query_row("SELECT link FROM app WHERE id = ?1", [id], |r| r.get(0)).optional().map_err(err)?.flatten();
        self.0.execute("DELETE FROM app WHERE id = ?1", [id]).map_err(err)?;
        Ok(link)
    }

    /// 没有 `id` 时新建一个。
    pub fn save_app_group(&self, id: Option<i64>, name: &str) -> Result<()> {
        let name = name.trim();
        if name.is_empty() {
            return Err("请写分组的名字".into());
        }
        if self.app_groups()?.iter().any(|g| g.name == name && Some(g.id) != id) {
            return Err(format!("已经有一个叫「{name}」的分组"));
        }
        match id {
            Some(id) => self.0.execute("UPDATE app_group SET name = ?2 WHERE id = ?1", params![id, name]),
            None => self.0.execute("INSERT INTO app_group (name) VALUES (?1)", [name]),
        }
        .map_err(err)?;
        Ok(())
    }

    /// 连同里面的应用一起移除，返回要删的副本。
    pub fn remove_app_group(&self, id: i64) -> Result<Vec<String>> {
        let links = self.apps(Some(id))?.into_iter().filter_map(|a| a.link).collect();
        self.0.execute("DELETE FROM app WHERE app_group = ?1", [id]).map_err(err)?;
        self.0.execute("DELETE FROM app_group WHERE id = ?1", [id]).map_err(err)?;
        Ok(links)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_work_apps_and_groups_apart() {
        let db = Db::memory().unwrap();
        let names = |db: &Db| db.app_groups().unwrap().into_iter().map(|g| g.name).collect::<Vec<_>>();
        assert_eq!(names(&db), ["社交", "音乐", "影视"]);
        let social = db.app_groups().unwrap()[0].id;
        assert!(db.add_app(None, "VS Code", From::Link("1.lnk")).unwrap());
        assert!(db.add_app(Some(social), "Discord", From::List("com.squirrel.Discord", Some("C:\\d.exe"))).unwrap());
        assert!(!db.add_app(Some(social), "discord", From::Link("2.lnk")).unwrap(), "同一组里不重复");
        assert!(db.add_app(None, "Discord", From::Link("3.lnk")).unwrap(), "两处都要也行");
        assert_eq!(db.apps(None).unwrap().len(), 2);
        assert_eq!(db.app_groups().unwrap()[0].apps[0].listed.as_deref(), Some("com.squirrel.Discord"));
        assert_eq!(db.app_groups().unwrap()[0].apps[0].target.as_deref(), Some("C:\\d.exe"));

        let code = db.apps(None).unwrap()[0].id;
        assert_eq!(db.remove_app(code).unwrap().as_deref(), Some("1.lnk"));
        assert_eq!(db.remove_app(code).unwrap(), None);
        assert!(db.app(code).is_err());

        db.save_app_group(None, " 学车 ").unwrap();
        assert!(db.save_app_group(None, "音乐").is_err() && db.save_app_group(None, " ").is_err());
        db.save_app_group(Some(social), "聊天").unwrap();
        assert_eq!(names(&db), ["聊天", "音乐", "影视", "学车"]);
        db.add_app(Some(social), "QQ", From::Link("4.lnk")).unwrap();
        assert_eq!(db.remove_app_group(social).unwrap(), ["4.lnk"]);
        assert_eq!(names(&db), ["音乐", "影视", "学车"]);
        // 删掉再建的不会用回旧编号，记着的开合状态不会串
        let last = db.app_groups().unwrap()[2].id;
        db.remove_app_group(last).unwrap();
        db.save_app_group(None, "新的").unwrap();
        assert!(db.app_groups().unwrap()[2].id > last);
    }
}
