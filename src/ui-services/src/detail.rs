//! `q1-ui game <id>` and `q1-ui store <id>`: what Steam holds about one game, as [[key, text, ...]] rows, read through
//! its page. The store's part is Steam's own StoreBrowse service; nothing is bought or changed here.
use super::{stream::call, Result};

// What both verbs write their rows with.
const HELPERS: &str = r#"
const clip = (v, n = 160) => String(v ?? '').slice(0, n);
const rows = [];
const put = (key, text, more = '', n = 0) => { if (text !== undefined && text !== null && text !== '') rows.push([key, clip(text, key === 'about' ? 700 : 200), clip(more), Math.max(0, Math.round(Number(n) || 0))]); };
"#;

// Steam's service classes have no stable name in its bundle: found by what they say they are (as in inbox.rs), once
// for each load of Steam's page: the search turns every module of it into text.
const SERVICES: &str = r#"
const ask = window.__q1ask ??= (() => {
let req; webpackChunksteamui.push([[Symbol('q1detail')], {}, r => { req = r; }]);
const src = Object.keys(req.m).map(id => [id, req.m[id].toString()]);
const box = src.filter(s => s[1].includes('static Init(') && s[1].includes('InitFromPacket'));
const Message = box.flatMap(s => Object.values(req(s[0]))).find(c => typeof c?.Init === 'function' && typeof c?.InitFromPacket === 'function');
const known = {};
const find = (service, method, request) => {
    const at = src.find(s => s[1].includes(`"${service}.${method}#1"`));
    const svc = Object.values(req(at[0])).find(k => typeof k?.[method] === 'function');
    let cls;
    for (const s of src) {
        if (cls || !s[1].includes(request)) continue;
        cls = Object.values(req(s[0])).find(c => { try { return new c().getClassName() === request; } catch { return false; } });
    }
    return { svc, cls };
};
return async (service, method, request, plain) => {
    const { svc, cls } = known[request] ??= find(service, method, request);
    const message = Message.Init(cls), body = message.Body(), full = cls.fromObject(plain);
    for (const key of Object.keys(plain)) body[`set_${key}`](full[key]());
    const reply = await svc[method](App.cm.GetServiceTransport(), message);
    if (reply.GetEResult() !== 1) throw 'no answer';
    return reply.Body().toObject();
};
})();
"#;

const GAME: &str = r#"
const app = appStore.GetAppOverviewByAppID(ID);
await Promise.allSettled([appDetailsStore.RequestAppDetails(ID), appDetailsStore.RequestDescriptionsData(ID),
    appDetailsStore.RequestAssociationData(ID), appDetailsStore.RequestAchievements(ID)]);
await new Promise(r => setTimeout(r, 1200));
const details = appDetailsStore.GetAppDetails(ID), words = appDetailsStore.GetDescriptions(ID);
const who = appDetailsStore.GetAssociations(ID), done = appDetailsStore.GetAchievements(ID);
put('about', words?.strSnippet);
put('developer', who?.rgDevelopers?.[0]?.strName ?? details?.strDeveloperName);
put('publisher', who?.rgPublishers?.[0]?.strName);
put('franchise', who?.rgFranchises?.[0]?.strName);
put('released', app?.rt_original_release_date || app?.rt_steam_release_date || '', '', app?.rt_original_release_date || app?.rt_steam_release_date);
if (done?.nTotal > 0) put('achievements', done.nTotal, '', done.nAchieved);
if (details?.lDiskSpaceRequiredBytes > 0) put('space', 'bytes', '', details.lDiskSpaceRequiredBytes);
if (app?.xbox_controller_support > 0) put('controller', app.xbox_controller_support === 2 ? 'Full Controller Support' : 'Partial Controller Support');
return rows;
"#;

const STORE: &str = r#"
// prices in the currency of where the headset is
const country = clip(await SteamClient.User.GetIPCountry().catch(() => '') || 'US', 2);
const reply = await ask('StoreBrowse', 'GetItems', 'CStoreBrowse_GetItems_Request', {
    ids: [{ appid: ID }], context: { language: 'english', country_code: country, steam_realm: 1 },
    data_request: { include_basic_info: true, include_reviews: true, include_release: true, include_assets: true,
        include_screenshots: true, include_all_purchase_options: true, include_tag_count: 14 } });
const item = reply.store_items?.[0];
if (!item || !item.name) throw 'no such game';
const at = 'https://shared.fastly.steamstatic.com/store_item_assets/';
const asset = f => f && item.assets?.asset_url_format ? at + item.assets.asset_url_format.replace('${FILENAME}', f) : '';
put('name', item.name);
put('about', item.basic_info?.short_description);
put('developer', item.basic_info?.developers?.[0]?.name);
put('publisher', item.basic_info?.publishers?.[0]?.name);
put('released', item.release?.steam_release_date, '', item.release?.steam_release_date);
const r = item.reviews?.summary_filtered;
if (r?.review_count) put('reviews', r.review_score_label, `${r.percent_positive}% of ${r.review_count.toLocaleString('en-US')}`, r.percent_positive);
put('header', asset(item.assets?.header));
const shot = item.screenshots?.all_ages_screenshots?.[0]?.filename;
if (shot) put('shot', at + shot);
for (const o of (item.purchase_options ?? []).slice(0, 4))
    put('option', o.purchase_option_name, o.formatted_final_price + (o.formatted_original_price ? '|' + o.formatted_original_price : ''), o.discount_pct);
if (!rows.some(v => v[0] === 'option') && item.is_free) put('option', item.name, 'Free');
// the names Steam's library filters by
for (const t of item.tags ?? []) put('tag', appStore.m_mapStoreTagLocalization?.[t.tagid]);
return rows;
"#;

/// Runs `game` or `store` for one app id and prints Steam's answer as JSON rows.
pub fn run(what: &str, id: u32) -> Result<()> {
    let body = if what == "game" { GAME } else { STORE };
    // The store service lookup is only needed for the store request.
    let services = if what == "game" { "" } else { SERVICES };
    println!(
        "{}",
        call(&format!("{HELPERS}{services}const ID = {id};{body}"))?
    );
    Ok(())
}
