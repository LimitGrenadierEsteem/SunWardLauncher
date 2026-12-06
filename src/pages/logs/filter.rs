//! Cache only matching indices, not log text; the empty filter is allocation-free.
use eframe::egui;
use std::sync::Arc;

#[derive(Clone)]
pub(super) enum LogSelection {
    All(usize),
    Filtered(Arc<Vec<usize>>),
}
impl LogSelection {
    pub(super) fn len(&self)->usize { match self { Self::All(n)=>*n, Self::Filtered(v)=>v.len() } }
    pub(super) fn is_empty(&self)->bool { self.len()==0 }
    pub(super) fn index(&self,i:usize)->usize { match self { Self::All(_)=>i, Self::Filtered(v)=>v[i] } }
}

#[derive(Clone)]
struct Cached {
    live:bool,
    revision:u64,
    count:usize,
    needle:String,
    indices:Arc<Vec<usize>>,
}
fn matches(line:&str,needle:&str)->bool {
    if line.is_ascii() && needle.is_ascii() {
        line.as_bytes().windows(needle.len()).any(|w|w.eq_ignore_ascii_case(needle.as_bytes()))
    } else {
        line.to_lowercase().contains(needle)
    }
}

pub(super) fn selection<'a>(ctx:&egui::Context,live:bool,revision:u64,count:usize,
    filter:&str,line:impl Fn(usize)->&'a str)->LogSelection {
    let key=egui::Id::new("sunward-log-filter-indices");
    let filter=filter.trim();
    if filter.is_empty() {
        ctx.data_mut(|d|d.remove::<Cached>(key));
        return LogSelection::All(count);
    }
    let needle=filter.to_lowercase();
    if let Some(cached)=ctx.data(|d|d.get_temp::<Cached>(key)) {
        if cached.live==live && cached.revision==revision && cached.count==count && cached.needle==needle {
            return LogSelection::Filtered(cached.indices);
        }
    }
    let indices=Arc::new((0..count).filter(|&i|matches(line(i),&needle)).collect::<Vec<usize>>());
    ctx.data_mut(|d|d.insert_temp(key,Cached{live,revision,count,needle,indices:indices.clone()}));
    LogSelection::Filtered(indices)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filter_reuses_indices_until_revision_changes() {
        let ctx=egui::Context::default();
        let lines=["Boot","FPS 42","ОШИБКА","fps 60"];
        let a=selection(&ctx,true,1,4," FPS ",|i|lines[i]);
        assert_eq!((a.len(),a.index(0),a.index(1)),(2,1,3));
        let b=selection(&ctx,true,1,4,"fps",|_|panic!("cached selection must not scan"));
        match (&a,&b) { (LogSelection::Filtered(a),LogSelection::Filtered(b))=>assert!(Arc::ptr_eq(a,b)),_=>panic!() }
        let c=selection(&ctx,true,2,4,"ошибка",|i|lines[i]);
        assert_eq!((c.len(),c.index(0)),(1,2));
        let all=selection(&ctx,true,2,4," ",|_|panic!("empty filter must not scan"));
        assert!(matches!(all,LogSelection::All(4)));
    }
}
