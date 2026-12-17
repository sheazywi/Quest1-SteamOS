//! Steam's notifications: `q1-ui notifications` prints [[kind,title,text,app,time,unread,picture],...], newest first,
//! and `q1-ui notifications read` marks them all read in the account. Steam keeps them on its servers and words them
//! in its own page, so the request goes through the page's connection and the words are the panel's. The message classes
//! have no stable name in Steam's bundle (2.19.3): they are found by what they say they are.
use super::{stream::call, Result};

// found once for each load of Steam's page: the search reads all of its modules
const SERVICE: &str = r#"
const found = window.__q1box ??= (() => {
let req; webpackChunksteamui.push([[Symbol('q1')], {}, r => { req = r; }]);
const src = Object.keys(req.m).map(id => [id, req.m[id].toString()]);
const at = src.find(s => s[1].includes('"SteamNotification.GetSteamNotifications#1"'));
const box = src.filter(s => s[1].includes('static Init(') && s[1].includes('InitFromPacket'));
if (!at || !box.length) throw 'no notifications in this Steam';
const list = Object.values(req(at[0]));
const service = list.find(k => typeof k?.GetSteamNotifications === 'function');
const named = n => list.find(c => { try { return new c().getClassName() === n; } catch { return false; } });
const Message = box.flatMap(s => Object.values(req(s[0])))
    .find(c => typeof c?.Init === 'function' && typeof c?.InitFromPacket === 'function');
return { service, message: n => Message.Init(named(n)) };
})();
const { service, message } = found;
const line = App.cm.GetServiceTransport();
"#;
const READ: &str = r#"
const m = message('CSteamNotification_GetSteamNotifications_Request');
m.Body().set_language(0); m.Body().set_include_read(true);
const r = await service.GetSteamNotifications(line, m);
if (r.GetEResult() !== 1) throw 'no answer';
const game = id => appStore.GetAppOverviewByAppID(Number(id))?.display_name ?? appInfoStore?.GetAppInfo?.(Number(id))?.name ?? '';
const friend = id => {
    const f = friendStore.allFriends.find(f => f.persona?.m_steamid?.GetAccountID?.() === Number(id) || f.accountid === Number(id));
    return [f?.display_name ?? '', String(f?.m_persona?.m_strAvatarHash ?? '')];
};
const word = (type, d) => {
    const app = Number(d.appid ?? d.app_id ?? 0) || 0, name = game(d.source_appid ?? app);
    const [who, face] = friend(d.requestor_id ?? d.requestorID ?? d.gifter_account ?? d.sender ?? d.account_id ?? 0);
    const some = Number(d.count ?? 1);
    switch (type) {
        case 2: return ['gift', 'You received a gift', who && `From ${who}`, app, face];
        case 3: return ['comment', 'New comment', d.title || who, app, face];
        case 4: return ['item', 'New item in your inventory', name, Number(d.source_appid) || app, ''];
        case 5: return ['friend', who ? `${who} wants to be your friend` : 'New friend request', 'Answer on your PC or phone', 0, face];
        case 6: return ['sale', d.title || 'A sale has started', d.body || '', app, ''];
        case 7: return ['download', `${name || 'A game'} can be preloaded`, '', app, ''];
        case 8: return ['sale', some > 1 ? `${some} games of your wishlist are on sale` : 'A game of your wishlist is on sale', name, app, ''];
        case 9: return ['item', 'New trade offer', who && `From ${who}`, 0, face];
        case 10: return ['other', d.title || 'Message from Steam', d.body || '', app, ''];
        case 11: return ['other', 'Steam Support has answered', '', 0, ''];
        case 12: return ['other', 'Your turn', name, app, ''];
        default: return ['other', d.title || 'Steam notification', d.body || name, app, ''];
    }
};
return r.Body().notifications().map(n => n.toObject()).filter(n => !n.hidden)
    .sort((a, b) => b.timestamp - a.timestamp).slice(0, 60).map(n => {
        let d = {}; try { d = JSON.parse(n.body_data || '{}'); } catch {}
        const [kind, title, text, app, face] = word(n.notification_type, d);
        return [kind, String(title).slice(0, 120), String(text || '').slice(0, 160), app, n.timestamp, !n.read,
            /^[0-9a-f]{40}$/i.test(face) && !/^0+$/.test(face) ? face.toLowerCase() : ''];
    });
"#;
const MARK: &str = r#"
const m = message('CSteamNotification_MarkNotificationsRead_Notification');
m.Body().set_mark_all_read(true); m.Body().set_timestamp(Math.floor(Date.now() / 1000));
service.MarkNotificationsRead(line, m);
return true;
"#;

/// Lists notifications (`what == None`) or marks them all read (`Some("read")`).
pub fn run(what: Option<&str>) -> Result<()> {
    let result = call(&format!(
        "{SERVICE}{}",
        if what == Some("read") { MARK } else { READ }
    ))?;
    if what.is_none() {
        println!("{result}");
    }
    Ok(())
}
