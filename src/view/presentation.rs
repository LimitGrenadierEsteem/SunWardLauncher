//! Universal recursive presentation renderer and native slot bridge.
use crate::{Launcher,Page,theme::*,providers::{
    presentation::{ActionId,Element,Node,Target,TextSource,BlockId},catalog::ProjectCatalog,
    view_model::{AboutViewModel,SessionDetails,SessionRowKind,PresetViewModel,StatusTone},commands::Command}};
use eframe::egui::{self,pos2,vec2,Align2,Color32,Rect,Stroke,Ui};
use super::screens::{links,news};

struct FrameData<'a>{
    catalog:&'a ProjectCatalog,about:Option<&'a AboutViewModel>,session:Option<&'a SessionDetails>,
    art:&'a egui::TextureHandle,mark:&'a egui::TextureHandle,
}
#[derive(Clone,Debug,PartialEq,Eq)]
enum Intent{About(ActionId),CatalogLink(String),Session(SessionRowKind),Preset(&'static str)}
fn text_value(source:TextSource,data:&FrameData<'_>)->String{
    use TextSource::*;
    let a=data.about;
    match source{
        NewsCount=>crate::i18n::catalog::message("news.latest",&[("count",&data.catalog.news.len().to_string())]),
        Project=>"Project".into(),
        RuntimeNote=>crate::i18n::catalog::message("runtime.folder",&[("folder",a.map_or("",|m|m.runtime_note.as_str()))]),
        Privacy=>crate::i18n::catalog::tr("The launcher connects only to GitHub, to check for a newer release (at start, unless turned off in Options) and to download one when you click Update. Discord presence talks to the Discord app on this PC when it is on. Reports open in your browser for you to check and submit. Settings live in %LOCALAPPDATA%\\ScarlettPort\\launcher.json.").into(),
        Licensing=>"Licensing".into(),
        LicenseNotice=>"Sunward PC is maintained by Kayla's Systems. Component licenses, copyright notices and upstream attribution are documented in LICENSE.md, CREDITS.md and runtime/UPSTREAM.md. No game files are included.".into(),
        WebStatus=>{
            use crate::i18n::Language::*;
            match a.map(|m|(m.language,m.web_configured)){
                Some((Ru,false))=>"Веб-сервис SunWard: не настроен (локальный режим)",
                Some((Fr,false))=>"Service web SunWard : non configuré (mode local)",
                Some((Es,false))=>"Servicio web SunWard: sin configurar (modo local)",
                Some((Ru,true))=>"Веб-сервис SunWard: настроен",
                Some((Fr,true))=>"Service web SunWard : configuré",
                Some((Es,true))=>"Servicio web SunWard: configurado",
                Some((_,true))=>"SunWard web service: configured",
                _=>"SunWard web service: not configured (local mode)",
            }.into()
        }
    }
}
pub(crate) fn draw_preset_selector(ui:&mut Ui,rect:Rect,id:&str,model:&PresetViewModel)->Option<&'static str>{
    use crate::{presets,theme::engine_controls as gta};
    if !ui.is_rect_visible(rect){return None;}
    let lang=model.language;
    let label=if model.world{format!("{} · {}",lang.tr("Preset","Пресет"),lang.preset_name(&model.current))}
        else{lang.tr("Preset · World only","Пресет · Только World").to_owned()};
    let mut next=None;
    let mut child=ui.new_child(egui::UiBuilder::new().id_salt(("preset-selector",id)).max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)));
    gta::apply(&mut child);child.set_width(rect.width());
    let response=child.add_enabled_ui(model.enabled,|ui|{
        gta::combo(ui,"presets",&label,|ui|{
            for preset in presets::ALL{
                if gta::option(ui,model.current==preset,lang.preset_name(preset)).on_hover_text(lang.preset_help(preset)).clicked(){next=Some(preset);}
            }
        })
    }).inner;
    response.response.on_hover_text(if model.world{lang.preset_help(&model.current)}else{lang.tr("World presets do not affect Classic XCL.","Пресеты World не влияют на Classic XCL.")});
    next
}
fn visible(node:&Node,data:&FrameData<'_>)->bool{
    match &node.element{
        Element::SessionRow{source}=>data.session.and_then(|m|m.row(*source)).is_some(),
        _=>true,
    }
}
struct ComponentFactory;
impl ComponentFactory{
    fn action(ui:&mut Ui,area:Rect,id:ActionId,data:&FrameData<'_>)->bool{
        let (label,width,icon,enabled)=match id{
            ActionId::RelocateRuntime=>("Look for engines",190.,Some(Icon::Refresh),data.about.is_some_and(|a|a.can_relocate)),
            ActionId::CopyVersion=>("Copy version",140.,None,true),
            ActionId::OpenRepository=>("Project repository",190.,Some(Icon::News),true),
            ActionId::CopyFontLicense=>("Copy Font Awesome license",240.,None,true),
        };
        let r=Rect::from_min_size(area.min,vec2(area.width().min(width),CONTROL));
        crate::providers::components::ComponentRegistry::action(ui,r,("presentation-action",id as u8),label,Kind::Secondary,enabled,icon)
    }
    fn draw(
        node:&Node,ui:&mut Ui,area:Rect,data:Option<&FrameData<'_>>,intents:&mut Vec<Intent>,
        native:&mut impl FnMut(&Element,&mut Ui,Rect)->f32,
    )->f32{
        if area.width()<=1.||!area.width().is_finite(){return area.top();}
        match &node.element{
            Element::Native{..}|Element::Block{..}|Element::DisplayGrid{..}|Element::RuntimeSections{..}|Element::FeatureSections{..}=>return native(&node.element,ui,area),
            Element::Deck{placements}=>{
                let mut bottom=area.top();
                for p in placements{
                    let r=Rect::from_min_size(pos2(area.left(),area.top()+p.y),vec2(area.width(),p.block.home_height().expect("validated deck")));
                    bottom=bottom.max(native(&Element::Block{block:p.block},ui,r));
                }
                return bottom;
            }
            _=>{}
        }

        ui.push_id(&node.id,|ui|{
            use Element::*;
            let bottom=match &node.element{
                Native{..}|Block{..}|Deck{..}|DisplayGrid{..}|RuntimeSections{..}|FeatureSections{..}=>unreachable!("handled before recursive draw"),
                Column{gap,children}=>{
                    let mut y=area.top();
                    for (i,child) in children.iter().filter(|n|data.is_none_or(|d|visible(n,d))).enumerate(){
                        if i!=0{y+=*gap;}
                        let rect=Rect::from_min_max(pos2(area.left(),y),pos2(area.right(),area.bottom().max(y)));
                        y=Self::draw(child,ui,rect,data,intents,native);
                    }
                    y
                }
                Split{ratio,gap,left,right}=>{
                    let width=(area.width()-gap).max(0.);
                    let x=area.left()+width*ratio;
                    let a=Rect::from_min_max(area.min,pos2(x,area.bottom()));
                    let b=Rect::from_min_max(pos2(x+gap,area.top()),area.max);
                    let clip=ui.clip_rect();
                    let mut bottom=area.top();
                    for (rect, child) in [(a,left),(b,right)] {
                        let child_bottom=ui.scope(|ui|{
                            ui.set_clip_rect(Rect::from_min_max(pos2(rect.left(),clip.top()),pos2(rect.right(),clip.bottom())).intersect(clip));
                            Self::draw(child,ui,rect,data,intents,native)
                        }).inner;
                        bottom=bottom.max(child_bottom);
                    }
                    bottom
                }
                Caption{source}=>{
                    caption(ui.painter(),area.min,Align2::LEFT_TOP,&text_value(*source,data.expect("text binding data")));
                    area.top()+20.
                }
                Text{source,max_width}=>{
                    let p=ui.painter();let value=text_value(*source,data.expect("text binding data"));
                    let g=p.layout(value,font(13.,"regular"),TEXT_MUTED,area.width().min(*max_width).max(1.));
                    let h=g.size().y;p.galley(area.min,g,TEXT_MUTED);area.top()+h
                }
                Spacer{height}=>area.top()+height,
                Rule{}=>{
                    let palette=crate::providers::theme_provider::palette(ui.ctx());
                    ui.painter().line_segment([area.min,pos2(area.right(),area.top())],Stroke::new(1.0_f32,palette.border));area.top()+1.
                }
                Brand{}=>{
                    let data=data.expect("brand data");
                    let p=ui.painter();
                    p.image(data.mark.id(),Rect::from_min_size(area.min,vec2(48.,48.)),Rect::from_min_max(pos2(0.,0.),pos2(1.,1.)),Color32::WHITE);
                    p.text(area.min+vec2(60.,4.),Align2::LEFT_TOP,"Sunward PC",font(20.,"bold"),TEXT);
                    p.text(area.min+vec2(60.,30.),Align2::LEFT_TOP,crate::i18n::catalog::message("language.version",&[("version",crate::VERSION)]),font(13.,"regular"),TEXT_MUTED);
                    area.top()+60.
                }
                Actions{items}=>{
                    let data=data.expect("action data");
                    // Use a vertical fallback when a narrow split cannot fit
                    // two independent hit targets. No overlapping buttons.
                    let stacked=area.width()<380.&&items.len()>1;
                    let cell=if stacked{area.width()}else{((area.width()-10.*items.len().saturating_sub(1) as f32)/items.len() as f32).min(250.)};
                    for (i,id) in items.iter().enumerate(){
                        let (x,y)=if stacked{(area.left(),area.top()+i as f32*(CONTROL+8.))}else{(area.left()+i as f32*(cell+10.),area.top())};
                        let r=Rect::from_min_size(pos2(x,y),vec2(cell.max(1.),CONTROL));
                        if Self::action(ui,r,*id,data){intents.push(Intent::About(*id));}
                    }
                    area.top()+if stacked{items.len() as f32*(CONTROL+8.)-8.}else{CONTROL}
                }
                Links{}=>links::list(ui,area,data.expect("catalog data").catalog,&mut |id|intents.push(Intent::CatalogLink(id))),
                NewsHero{}=>{let data=data.expect("news data");news::featured(ui,area,data.catalog,data.art);area.bottom()},
                NewsArchive{}=>{let data=data.expect("news data");news::archive(ui,area,data.catalog,data.art);area.bottom()},
                SessionRow{source}=>{
                    let Some(model)=data.expect("session data").session.and_then(|m|m.row(*source))else{return area.top();};
                    use SessionRowKind as K;
                    let (id,title,icon)=match source{
                        K::Update=>("row-update","Update available",Icon::Download),K::Files=>("row-game","Game files",Icon::Folder),
                        K::Engine=>("row-runtime","Engine",Icon::Server),K::Shaders=>("row-shaders","Shaders",Icon::Download),
                        K::Pipelines=>("row-world","World pipelines",Icon::Server),K::Controller=>("row-pad","Controller",Icon::Play),
                        K::Performance=>("row-fps","Performance",Icon::History),
                    };
                    let r=Rect::from_min_size(area.min,vec2(area.width(),52.));
                    let palette=crate::providers::theme_provider::palette(ui.ctx());
                    let color=match model.tone{StatusTone::Neutral=>None,StatusTone::Accent=>Some(palette.accent),StatusTone::Success=>Some(SUCCESS),StatusTone::Warning=>Some(WARNING)};
                    if section_row(ui,r,id,icon,title,&model.detail,Status{text:&model.status,color},model.enabled){intents.push(Intent::Session(*source));}
                    r.bottom()
                }
                SessionPreset{}=>{
                    let Some(model)=data.expect("session data").session.map(|m|&m.preset)else{return area.top();};
                    let rect=Rect::from_min_size(area.min,vec2(area.width(),52.));
                    let select_width=(rect.width()*0.43).clamp(195.,300.);
                    let select=Rect::from_center_size(pos2(rect.right()-select_width/2.-8.,rect.center().y),vec2(select_width,CONTROL));
                    let hit=Rect::from_min_max(rect.min,pos2(select.left()-8.,rect.bottom()));
                    let palette=crate::providers::theme_provider::palette(ui.ctx());
                    ui.painter().rect_filled(rect,palette.radius,palette.panel);
                    ui.painter().rect_stroke(rect,palette.radius,Stroke::new(1.0_f32,palette.border),egui::StrokeKind::Inside);
                    if section_row(ui,hit,"row-preset",Icon::Sliders,model.language.tr("Preset","Пресет"),&model.detail,Status{text:"",color:None},true){intents.push(Intent::Session(SessionRowKind::Engine));}
                    if let Some(preset)=draw_preset_selector(ui,select,"session",model){intents.push(Intent::Preset(preset));}
                    rect.bottom()
                }
            };
            bottom.max(area.top())
        }).inner
    }
}
impl Launcher{
    pub(in crate::view) fn presentation_package_panel(&mut self,ui:&mut Ui,area:Rect)->f32{
        use crate::providers::presentation::PackageSource;
        let status=self.providers.presentation.status();
        let w=area.width().min(640.);
        let row=Rect::from_min_size(area.min+vec2(0.,26.),vec2(w,58.));
        caption(ui.painter(),area.min,Align2::LEFT_TOP,"Presentation packages");
        let detail=format!("{} custom screens / automatic reload",status.overrides);
        setting_row(ui,row,"presentation-package","Interface package",&detail,280.,None);
        let field=Rect::from_min_size(pos2(row.right()-268.,row.center().y-19.),vec2(252.,38.));
        let mut next=None;
        let mut child=ui.new_child(egui::UiBuilder::new().id_salt("presentation-package-select").max_rect(field).layout(egui::Layout::top_down(egui::Align::Min)));
        crate::theme::engine_controls::apply(&mut child);
        child.set_width(field.width());
        child.add_enabled_ui(status.writable,|ui|{
            crate::theme::engine_controls::combo(ui,"packages",status.source.label(),|ui|{
                let mut choices=vec![PackageSource::Bundled{},PackageSource::Local{}];
                choices.extend(status.packages.iter().map(|id|PackageSource::Named{id:id.clone()}));
                for choice in choices{
                    if crate::theme::engine_controls::option(ui,status.source==choice,choice.label()).clicked(){next=Some(choice);}
                }
            })
        });
        if let Some(source)=next{self.dispatch(Command::SelectPresentation(source));}
        let y=row.bottom()+8.;
        for (i,(label,cmd)) in [("Reload / scan",Command::ReloadPresentation),("Open packages",Command::OpenPresentationFolder),("Create example",Command::CreatePresentationExample)].into_iter().enumerate(){
            let r=Rect::from_min_size(pos2(row.left()+i as f32*150.,y),vec2(142.,32.));
            if button(ui,r,("presentation-package-action",i),label,Kind::Secondary,status.writable,None){self.dispatch(cmd);}
        }
        let note=status.error.as_deref().unwrap_or("Validated local packages. No scripts or network access.");
        let color=if status.error.is_some(){WARNING}else{TEXT_MUTED};
        ui.painter().text(pos2(row.left(),y+38.),Align2::LEFT_TOP,fit(ui,note,font(12.,"regular"),w),font(12.,"regular"),color);
        let tree_area=Rect::from_min_max(pos2(area.left(),y+62.),pos2(area.left()+w,area.bottom().max(y+62.)));
        super::presentation_tree::inspector(ui,tree_area,self.providers.presentation.as_ref(),status.revision)
    }
    fn settings_group(&mut self,block:BlockId,ui:&mut Ui,rect:Rect)->f32{
        use BlockId::*;
        let lang=self.config.language;
        let (title,lead,offset)=match block{
            GameFolder=>(lang.tr("Game folder","Папка игры"),Icon::Folder,10.),
            GameEngine=>(lang.tr("Engine","Движок"),Icon::Server,18.),
            GameSaves=>(lang.tr("Saves","Сохранения"),Icon::History,10.),
            OptionLanguage=>(lang.tr("Language","Язык"),Icon::News,18.),
            OptionAccessibility=>(lang.tr("Accessibility","Доступность"),Icon::User,18.),
            OptionTheme=>(lang.tr("Appearance","Оформление"),Icon::Mods,18.),
            OptionPlay=>(lang.tr("Play options","Параметры запуска"),Icon::Play,18.),
            OptionCache=>(lang.tr("Cache location","Кэш"),Icon::Folder,10.),
            OptionIntegrations=>(lang.tr("Integrations","Интеграции"),Icon::Refresh,0.),
            _=>unreachable!(),
        };
        let saved_bottom=self.page_bottom;
        let end=crate::theme::tree::fixed_group(ui,rect,egui::Id::new(("settings-tree-group",block as u8)),title,lead,offset,|ui,body|{
            match block{
                GameFolder|GameEngine|GameSaves=>self.game_settings_block(block,ui,body),
                _=>self.options_block(block,ui,body),
            }
        });
        // The flow tree, not the native leaf's full extent, owns the scroll.
        self.page_bottom=saved_bottom;
        end
    }
    fn presentation_block(&mut self,block:BlockId,ui:&mut Ui,rect:Rect,time:f32)->f32{
        use BlockId::*;
        match block{
            HomeReadiness|HomeSelectors|HomePrimary|HomeProgress|HomeSecondary|HomeStatus=>self.home_block(block,ui,rect,time),
            SetupBanner|SetupCards|SetupPreparation=>self.setup_block(block,ui,rect,time),
            WelcomeHeader=>self.welcome_header(ui,rect),
            WelcomeStepper=>self.welcome_stepper(ui,rect),
            WelcomeBody=>self.welcome_body(ui,rect,time),
            FilesToolbar=>self.files_toolbar(ui,rect),
            FilesReport=>self.files_report(ui,rect),
            SavesToolbar=>self.saves_toolbar(ui,rect),
            SavesReport=>self.saves_report(ui,rect),
            LogsToolbar=>self.logs_toolbar(ui,rect),
            LogsText=>self.logs_text(ui,rect),
            LogsCrashes=>{self.draw_crash_tools(ui,rect);rect.bottom()},
            GameFolder|GameEngine|GameSaves|OptionLanguage|OptionAccessibility|OptionTheme|OptionPlay|OptionCache|OptionIntegrations=>self.settings_group(block,ui,rect),
            PackageManager=>self.options_block(block,ui,rect),
        }
    }
    pub(super) fn presentation_page(&mut self,ui:&mut Ui,area:Rect,target:Target,time:f32){
        let tree=self.providers.presentation.tree(target);
        let assets=matches!(target,Target::News|Target::Links|Target::About|Target::Session).then(||(
            self.ui_snapshot().catalog.clone(),
            (target==Target::About).then(||self.about_view_model()),
            (target==Target::Session).then(||self.session_details()),
            self.art.clone(),self.mark.clone()
        ));
        let data=assets.as_ref().map(|(catalog,about,session,art,mark)|FrameData{catalog,about:about.as_ref(),session:session.as_ref(),art,mark});
        let mut intents=Vec::new();
        let area=if target==Target::Home{self.draw_home_deck(ui,area).shrink(16.)}else{area};
        let original_page=self.page;
        let original_tab=self.settings_tab;
        let bottom=ComponentFactory::draw(&tree,ui,area,data.as_ref(),&mut intents,&mut |element,ui,rect|{
            if self.page!=original_page||self.settings_tab!=original_tab||self.modal_state().blocks(){ui.disable();}
            match element{
                Element::Native{slot:Target::Settings}=>{self.settings_page(ui,rect);self.page_bottom},
                Element::Native{slot:Target::Updates}=>{self.draw_updates_page(ui,rect);rect.bottom()},
                Element::Block{block}=>self.presentation_block(*block,ui,rect,time),
                Element::DisplayGrid{rows}=>{self.settings_display(ui,rect,rows);self.page_bottom},
                Element::RuntimeSections{sections}=>{self.settings_runtime(ui,rect,sections);rect.bottom()},
                Element::FeatureSections{sections}=>{self.settings_features(ui,rect,sections);rect.bottom()},
                _=>unreachable!("validated component bridge"),
            }
        });
        self.page_bottom=self.page_bottom.max(bottom);
        if target==Target::Session{ui.ctx().request_repaint_after(std::time::Duration::from_secs(2));}
        // Only a live, enabled screen may emit intents. Modal/animation
        // rendering and external trees cannot bypass this native boundary.
        if self.modal_state().blocks()||!ui.is_enabled(){return;}
        for intent in intents{
            match intent{
                Intent::CatalogLink(id) if self.page==Page::Links=>self.dispatch(Command::OpenCatalogLink(id)),
                Intent::About(id) if self.page==Page::Settings&&self.settings_tab==3=>{
                    let cmd=match id{
                        ActionId::RelocateRuntime=>Command::RelocateRuntime,
                        ActionId::CopyVersion=>Command::CopyVersion,
                        ActionId::OpenRepository=>Command::OpenRepository,
                        ActionId::CopyFontLicense=>Command::CopyFontLicense,
                    };self.dispatch(cmd);
                }
                Intent::Session(row) if self.page==Page::Session=>{
                    use SessionRowKind as K;
                    let cmd=match row{K::Update=>Command::UpdateNow,K::Files=>Command::OpenSettings(0),K::Engine=>Command::OpenSettings(4),
                        K::Shaders=>Command::Navigate(Page::Setup),K::Pipelines=>Command::BuildPipelines,K::Controller=>continue,K::Performance=>Command::Navigate(Page::Logs)};
                    self.dispatch(cmd);
                }
                Intent::Preset(preset) if self.page==Page::Session=>self.dispatch(Command::SelectPreset(preset)),
                _=>{}
            }
        }
    }
}


#[cfg(test)]
mod tests{
    use super::*;
    use crate::providers::{catalog::{LocalCatalog,CatalogProvider},presentation::{LocalPresentation,PresentationProvider}};
    use egui::{Event,Modifiers,PointerButton,RawInput};
    #[test]
    fn declarative_link_rows_emit_only_the_clicked_catalog_identity(){
        let ctx=egui::Context::default();
        crate::theme::install(&ctx);
        let catalog=LocalCatalog::new(None).snapshot();
        let image=egui::ColorImage::new([1,1],Color32::WHITE);
        let asset=ctx.load_texture("presentation-test",image,egui::TextureOptions::NEAREST);
        let data=FrameData{catalog:&catalog,about:None,session:None,art:&asset,mark:&asset};
        let root=LocalPresentation::new(None).tree(Target::Links);
        let area=Rect::from_min_size(pos2(20.,20.),vec2(640.,400.));
        let at=pos2(200.,area.top()+28.+29.);
        let frame=|time:f64,press:Option<bool>,enabled:bool|{
            let mut input=RawInput{time:Some(time),screen_rect:Some(Rect::from_min_size(pos2(0.,0.),vec2(720.,500.))),..Default::default()};
            if let Some(pressed)=press{
                input.events.push(Event::PointerMoved(at));
                input.events.push(Event::PointerButton{pos:at,button:PointerButton::Primary,pressed,modifiers:Modifiers::NONE});
            }
            let mut intents=Vec::new();
            let _=ctx.run(input,|ctx|{
                egui::CentralPanel::default().show(ctx,|ui|{
                    ui.add_enabled_ui(enabled,|ui|{
                        let bottom=ComponentFactory::draw(&root,ui,area,Some(&data),&mut intents,&mut |_,_,_|panic!("catalog tree cannot call native slot"));
                        assert_eq!(bottom,area.top()+28.+68.*catalog.links.len() as f32);
                    });
                });
            });
            intents
        };
        assert!(frame(0.,None,true).is_empty());
        assert!(frame(0.02,Some(true),true).is_empty());
        assert_eq!(frame(0.04,Some(false),true),vec![Intent::CatalogLink(catalog.links[0].id.clone())]);
        assert!(frame(0.06,None,true).is_empty());
        assert!(frame(0.08,None,false).is_empty());
        assert!(frame(0.10,Some(true),false).is_empty());
        assert!(frame(0.12,Some(false),false).is_empty());
    }
    #[test]
    fn critical_native_slot_invokes_its_trusted_renderer_exactly_once(){
        let ctx=egui::Context::default();
        let root=LocalPresentation::new(None).tree(Target::Settings);
        let rect=Rect::from_min_size(pos2(20.,20.),vec2(640.,400.));
        let mut calls=0;
        let _=ctx.run(RawInput::default(),|ctx|{
            egui::CentralPanel::default().show(ctx,|ui|{
                let mut intents=Vec::new();
                let bottom=ComponentFactory::draw(&root,ui,rect,None,&mut intents,&mut |slot,_,area|{
                    assert!(matches!(slot,Element::Native{slot:Target::Settings}));assert_eq!(area,rect);calls+=1;area.bottom()
                });
                assert!(intents.is_empty());assert_eq!(bottom,rect.bottom());
            });
        });
        assert_eq!(calls,1);
    }
}
