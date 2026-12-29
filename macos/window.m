// Pinpoint's platform adapter. All rendering, hit testing and data live in Rust.
#import <AppKit/AppKit.h>
#import <Carbon/Carbon.h>

extern void pp_screen(size_t,size_t,int,int);
extern void pp_binding(size_t,unsigned);
extern const unsigned char *pp_image(float,int *,int);
extern const unsigned char *pp_overlay(int *,const char *);
extern void pp_app(const char *,const char *);
extern void pp_save(void);
extern int pp_event(int,int,int,int);

static NSWindow *editor;
static NSPanel *overlay;
static NSImageView *sprite;
static BOOL smoke;
static BOOL hidden;
static NSStatusItem *statusItem;
static void hideEditor(void);
static void showEditor(void);
static NSArray<NSScreen *> *displays;
static EventHotKeyRef keys[3];
static void updateOverlay(void);
static NSTimer *trackingTimer;

static NSString *appID(NSRunningApplication *app){
    return app.bundleIdentifier ?: app.executableURL.path;
}
static void refreshApps(void){
    pp_app(NULL,NULL);
    for(NSRunningApplication *app in NSWorkspace.sharedWorkspace.runningApplications){
        if(app.processIdentifier==NSRunningApplication.currentApplication.processIdentifier ||
           app.activationPolicy!=NSApplicationActivationPolicyRegular || !appID(app).length || !app.localizedName.length)continue;
        pp_app(appID(app).UTF8String,app.localizedName.UTF8String);
    }
    pp_app("",NULL);
}

static NSImage *bitmap(const unsigned char *bytes,int w,int h,NSSize points){
    // NSImage owns an independent copy. Rust may evict its cache on minimize.
    NSData *data=[NSData dataWithBytes:bytes length:(NSUInteger)w*h*4];
    CGDataProviderRef provider=CGDataProviderCreateWithCFData((__bridge CFDataRef)data);
    CGColorSpaceRef rgb=CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGImageRef image=CGImageCreate(w,h,8,32,w*4,rgb,kCGImageAlphaPremultipliedLast|kCGBitmapByteOrder32Big,provider,NULL,false,kCGRenderingIntentDefault);
    NSImage *result=[[NSImage alloc] initWithCGImage:image size:points];
    CGImageRelease(image); CGColorSpaceRelease(rgb); CGDataProviderRelease(provider);
    return result;
}

@interface MainWindow:NSWindow
@end
@implementation MainWindow
-(BOOL)canBecomeKeyWindow{return YES;}
-(BOOL)canBecomeMainWindow{return YES;}
@end

@interface EditorView:NSImageView
@property(strong) NSTimer *pending;
@property(strong) NSTimer *frames;
@property(strong) NSTrackingArea *tracking;
-(void)refresh;
-(void)changed:(int)code;
@end
static EditorView *view;

@implementation EditorView
-(BOOL)acceptsFirstResponder{return YES;}
-(void)refresh {
    if(hidden || editor.miniaturized){[self.frames invalidate]; self.frames=nil;return;}
    int dims[3]={0};
    float scale=self.bounds.size.width/1080.0*editor.backingScaleFactor;
    const unsigned char *buf=pp_image(scale,dims,!NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion);
    if(buf) self.image=bitmap(buf,dims[0],dims[1],self.bounds.size);
    if(dims[2] && !self.frames){
        self.frames=[NSTimer timerWithTimeInterval:1./60. repeats:YES block:^(NSTimer *timer){[view refresh];}];
        [NSRunLoop.mainRunLoop addTimer:self.frames forMode:NSRunLoopCommonModes];
    }else if(!dims[2]){[self.frames invalidate];self.frames=nil;}
}
-(void)changed:(int)code{
    if(!code)return;
    if(code==2){[editor performWindowDragWithEvent:NSApp.currentEvent];return;}
    if(code==3){[editor miniaturize:nil];return;}
    if(code==4){hideEditor();return;}
    if(code==6){[NSApp terminate:nil];return;}
    if(code==1){
        updateOverlay();
        [self.pending invalidate];
        self.pending=[NSTimer scheduledTimerWithTimeInterval:0.35 repeats:NO block:^(NSTimer *timer){if(!smoke)pp_save();}];
    }
    [self refresh];
}
-(void)updateTrackingAreas{
    [super updateTrackingAreas];
    if(self.tracking)[self removeTrackingArea:self.tracking];
    self.tracking=[[NSTrackingArea alloc]initWithRect:NSZeroRect options:NSTrackingInVisibleRect|NSTrackingMouseMoved|NSTrackingMouseEnteredAndExited|NSTrackingActiveInKeyWindow owner:self userInfo:nil];
    [self addTrackingArea:self.tracking];
}
-(void)handle:(NSEvent *)event kind:(int)kind value:(int)v{
    NSPoint pt=[self convertPoint:event.locationInWindow fromView:nil];
    int x=lround(pt.x*1080/self.bounds.size.width);
    int y=lround((self.isFlipped?pt.y:self.bounds.size.height-pt.y)*732/self.bounds.size.height);
    if(kind==0 && pp_event(10,x,y,0))refreshApps();
    [self changed:pp_event(kind,x,y,v)];
    if(kind==1){
        int cursor=pp_event(8,0,0,0);
        [(cursor==1?NSCursor.pointingHandCursor:cursor==2?NSCursor.IBeamCursor:NSCursor.arrowCursor) set];
    }
}
-(void)mouseDown:(NSEvent *)e{[self.window makeFirstResponder:self];[self handle:e kind:0 value:0];}
-(void)mouseUp:(NSEvent *)e{[self handle:e kind:2 value:0];}
-(void)mouseDragged:(NSEvent *)e{[self handle:e kind:1 value:0];}
-(void)mouseMoved:(NSEvent *)e{[self handle:e kind:1 value:0];}
-(void)mouseExited:(NSEvent *)e{[NSCursor.arrowCursor set];if(!(NSEvent.pressedMouseButtons&1))[self changed:pp_event(1,-500,-500,0)];}
-(void)scrollWheel:(NSEvent *)e{if(e.scrollingDeltaY!=0)[self handle:e kind:6 value:e.scrollingDeltaY>0?1:-1];}
-(void)text:(NSString *)str{
    for(NSUInteger i=0;i<MIN(str.length,64);i++)pp_event(3,0,0,[str characterAtIndex:i]);
    [self refresh];
}
-(BOOL)performKeyEquivalent:(NSEvent *)e{
    if(e.modifierFlags&NSEventModifierFlagCommand){
        NSString *s=e.charactersIgnoringModifiers.lowercaseString;
        if([s isEqualToString:@"q"]){[NSApp terminate:nil];return YES;}
        if([s isEqualToString:@"w"]){hideEditor();return YES;}
        if([s isEqualToString:@"m"]){[editor miniaturize:nil];return YES;}
        if([s isEqualToString:@"v"] && pp_event(9,0,0,0)){[self text:[NSPasteboard.generalPasteboard stringForType:NSPasteboardTypeString]];return YES;}
        if(s.length==1 && [@"zydr123456789" containsString:s]){
            int k=[s characterAtIndex:0];if(k=='z' && (e.modifierFlags&NSEventModifierFlagShift))k='y';
            [self changed:pp_event(5,0,0,k)];return YES;
        }
    }
    return [super performKeyEquivalent:e];
}
-(void)keyDown:(NSEvent *)e{
    int k=0;
    switch(e.keyCode){
        case kVK_Escape:k=1;break;
        case kVK_Return:case kVK_ANSI_KeypadEnter:k=2;break;
        case kVK_Delete:case kVK_ForwardDelete:
            if(pp_event(9,0,0,0)){[self text:@"\b"];return;}k=3;break;
        case kVK_LeftArrow:case kVK_DownArrow:k=4;break;
        case kVK_RightArrow:case kVK_UpArrow:k=5;break;
        default:if(!(e.modifierFlags&NSEventModifierFlagCommand))[self text:e.characters];return;
    }
    [self changed:pp_event(4,0,0,k)];
}
@end

int pp_copy(const char *text){
    NSPasteboard *p=NSPasteboard.generalPasteboard;
    [p clearContents];
    return [p setString:[NSString stringWithUTF8String:text] forType:NSPasteboardTypeString];
}
int pp_paste(char *buf,size_t capacity){
    NSString *code=[NSPasteboard.generalPasteboard stringForType:NSPasteboardTypeString];
    return [code getCString:buf maxLength:capacity encoding:NSUTF8StringEncoding];
}
int pp_open_release(void){
    return [NSWorkspace.sharedWorkspace openURL:[NSURL URLWithString:@"https://github.com/rokas-c/Pinpoint/releases/latest"]];
}
void pp_update_ready(void){
    dispatch_async(dispatch_get_main_queue(),^{[view refresh];});
}
size_t pp_download(const char *url, unsigned char *buf, size_t capacity){
    @autoreleasepool {
        NSURL *source=[NSURL URLWithString:[NSString stringWithUTF8String:url]];
        NSURLSessionConfiguration *config=NSURLSessionConfiguration.ephemeralSessionConfiguration;
        config.timeoutIntervalForResource=18;
        config.HTTPShouldSetCookies=NO;
        config.HTTPAdditionalHeaders=@{@"User-Agent":@"Pinpoint/1.4"};
        NSURLSession *session=[NSURLSession sessionWithConfiguration:config];
        dispatch_semaphore_t done=dispatch_semaphore_create(0);
        __block NSData *result=nil;
        [[session dataTaskWithURL:source completionHandler:^(NSData *data, NSURLResponse *res, NSError *err){
            if(!err && data.length<=capacity && [(NSHTTPURLResponse*)res statusCode]==200)result=data;
            dispatch_semaphore_signal(done);
        }] resume];
        dispatch_semaphore_wait(done,DISPATCH_TIME_FOREVER);
        [session finishTasksAndInvalidate];
        if(result.length)[result getBytes:buf length:result.length];
        return result.length;
    }
}
void pp_scene_ready(void){
    dispatch_async(dispatch_get_main_queue(),^{pp_event(11,0,0,0);[view refresh];});
}
static void releaseEditor(void){
    [view.frames invalidate];view.frames=nil;
    [view.pending invalidate];view.pending=nil;
    pp_event(4,0,0,6);if(!smoke)pp_save();
    view.image=nil;pp_image(0,NULL,0);
}
static void hideEditor(void){
    hidden=YES;[editor orderOut:nil];releaseEditor();updateOverlay();
}
static void showEditor(void){
    hidden=NO;
    if(editor.miniaturized)[editor deminiaturize:nil];
    [view refresh];[editor makeKeyAndOrderFront:nil];[editor makeFirstResponder:view];
    [NSApp activateIgnoringOtherApps:YES];updateOverlay();
}

static void readDisplays(void){
    displays=NSScreen.screens;
    for(NSUInteger i=0;i<displays.count;i++){
        NSScreen *s=displays[i];
        pp_screen(i,displays.count,lround(s.frame.size.width*s.backingScaleFactor),lround(s.frame.size.height*s.backingScaleFactor));
    }
}
// Quartz bounds are in points with origin at the top-left of the primary
// display. Only geometry and owner IDs are used. No pixels or titles are read.
static NSRect activeFrame(pid_t pid){
    NSArray *windows=CFBridgingRelease(CGWindowListCopyWindowInfo(kCGWindowListOptionOnScreenOnly|kCGWindowListExcludeDesktopElements,kCGNullWindowID));
    for(NSDictionary *w in windows){
        if([w[(__bridge NSString*)kCGWindowOwnerPID] intValue]!=pid ||
           [w[(__bridge NSString*)kCGWindowLayer] intValue]!=0)continue;
        CGRect r;
        if(!CGRectMakeWithDictionaryRepresentation((__bridge CFDictionaryRef)w[(__bridge NSString*)kCGWindowBounds],&r)||
            r.size.width<32||r.size.height<32)continue;
        return NSMakeRect(r.origin.x,NSMaxY(displays.firstObject.frame)-CGRectGetMaxY(r),r.size.width,r.size.height);
    }
    return NSZeroRect;
}
static void placeOverlay(BOOL movedOnly){
    int info[5]={0};
    NSRunningApplication *front=NSWorkspace.sharedWorkspace.frontmostApplication;
    const unsigned char *buf=pp_overlay(info,appID(front).UTF8String);
    if(!buf || !info[4]){
        [trackingTimer invalidate];trackingTimer=nil;
    }
    if(!buf || !displays.count){[overlay orderOut:nil];return;}
    NSScreen *s=displays[MIN((NSUInteger)info[0],displays.count-1)];
    NSRect area=s.frame;
    if(info[4]){
        if(!trackingTimer){
            trackingTimer=[NSTimer scheduledTimerWithTimeInterval:0.25 repeats:YES block:^(NSTimer *t){placeOverlay(YES);}];
            trackingTimer.tolerance=0.04;
        }
        area=activeFrame(front.processIdentifier);
        if(NSIsEmptyRect(area)){[overlay orderOut:nil];return;}
        s=nil;
        for(NSScreen *candidate in displays){
            if(NSPointInRect(NSMakePoint(NSMidX(area),NSMidY(area)),candidate.frame)){s=candidate;break;}
        }
        if(!s){[overlay orderOut:nil];return;}
    }
    CGFloat d=s.backingScaleFactor;
    NSPoint center=NSMakePoint(NSMinX(area)+(floor(area.size.width*d/2)+info[1])/d,
                                NSMaxY(area)-(floor(area.size.height*d/2)+info[2])/d);
    CGFloat size=info[3]/d;
    NSRect frame=NSMakeRect(center.x-size/2,center.y-size/2,size,size);
    if(movedOnly&&overlay.visible&&NSEqualRects(frame,overlay.frame))return;
    [overlay setFrame:frame display:NO];
    sprite.image=bitmap(buf,info[3],info[3],frame.size);
    [overlay orderFrontRegardless];
}
static void updateOverlay(void){placeOverlay(NO);}
static OSStatus hotkey(EventHandlerCallRef handler,EventRef event,void *ref){
    EventHotKeyID kid={0};
    if(GetEventParameter(event,kEventParamDirectObject,typeEventHotKeyID,NULL,sizeof(kid),NULL,&kid)!=noErr||kid.signature!='Ppnt')return eventNotHandledErr;
    if(kid.id==3){
        if(editor.keyWindow && !editor.miniaturized)[editor miniaturize:nil];
        else showEditor();
    }else [view changed:pp_event(7,0,0,kid.id)];
    return noErr;
}
static void setupKeys(void){
    EventTypeSpec event={kEventClassKeyboard,kEventHotKeyPressed};
    InstallApplicationEventHandler(&hotkey,1,&event,NULL,NULL);
    const int codes[3][3]={{kVK_ANSI_X,kVK_ANSI_H,kVK_ANSI_V},{kVK_ANSI_N,kVK_ANSI_P,kVK_ANSI_L},{kVK_ANSI_E,kVK_ANSI_J,kVK_ANSI_K}};
    const char *names[]={"XHV","NPL","EJK"};
    for(int i=0;i<3;i++){
        EventHotKeyID kid={'Ppnt',i+1};
        for(int j=0;j<3;j++){
            if(RegisterEventHotKey(codes[i][j],controlKey|optionKey,kid,GetApplicationEventTarget(),0,&keys[i])==noErr){
                pp_binding(i,names[i][j]);break;
            }
        }
    }
}

// Resolve the glass class at runtime, including when built with an older SDK.
@protocol PinpointGlass <NSObject>
@property CGFloat cornerRadius;
@property(strong) NSView *contentView;
@end

@interface Delegate:NSObject<NSApplicationDelegate,NSWindowDelegate>
@end
@implementation Delegate
-(void)showPinpoint:(id)sender{showEditor();}
-(void)toggleSight:(id)sender{[view changed:pp_event(7,0,0,1)];}
-(void)nextSight:(id)sender{[view changed:pp_event(7,0,0,2)];}
-(void)installStatusMenu{
    statusItem=[NSStatusBar.systemStatusBar statusItemWithLength:NSSquareStatusItemLength];
    statusItem.button.image=[NSImage imageWithSystemSymbolName:@"scope" accessibilityDescription:@"Pinpoint"];
    if(!statusItem.button.image)statusItem.button.title=@"P";
    NSMenu *menu=[[NSMenu alloc] initWithTitle:@"Pinpoint"];
    [menu addItemWithTitle:@"Open Pinpoint" action:@selector(showPinpoint:) keyEquivalent:@""].target=self;
    [menu addItemWithTitle:@"Toggle crosshair" action:@selector(toggleSight:) keyEquivalent:@""].target=self;
    [menu addItemWithTitle:@"Next preset" action:@selector(nextSight:) keyEquivalent:@""].target=self;
    [menu addItem:NSMenuItem.separatorItem];
    [menu addItemWithTitle:@"Quit Pinpoint" action:@selector(terminate:) keyEquivalent:@"q"].target=NSApp;
    statusItem.menu=menu;
}
-(BOOL)windowShouldClose:(NSWindow *)window{hideEditor();return NO;}
-(void)applicationDidFinishLaunching:(NSNotification *)n{
    readDisplays();
    if(!displays.count)exit(21);
    NSRect area=displays.firstObject.visibleFrame;
    CGFloat scale=MIN(1.,MIN((area.size.width-20)/1080.,(area.size.height-20)/732.));
    NSRect rect=NSMakeRect(0,0,round(1080*scale),round(732*scale));
    editor=[[MainWindow alloc]initWithContentRect:rect styleMask:NSWindowStyleMaskBorderless|NSWindowStyleMaskMiniaturizable backing:NSBackingStoreBuffered defer:NO];
    editor.title=@"Pinpoint";editor.opaque=NO;editor.backgroundColor=NSColor.clearColor;
    editor.hasShadow=YES;editor.acceptsMouseMovedEvents=YES;editor.releasedWhenClosed=NO;
    view=[[EditorView alloc]initWithFrame:rect];
    view.imageScaling=NSImageScaleAxesIndependently;view.wantsLayer=YES;
    view.layer.cornerRadius=16;view.layer.masksToBounds=YES;
    editor.appearance=[NSAppearance appearanceNamed:NSAppearanceNameDarkAqua];
    NSView *surface=nil;
    Class nativeGlass=NSClassFromString(@"NSGlassEffectView");
    if (nativeGlass && [nativeGlass instancesRespondToSelector:@selector(setContentView:)] &&
                       [nativeGlass instancesRespondToSelector:@selector(setCornerRadius:)]) {
        NSView<PinpointGlass> *glass=[[nativeGlass alloc]initWithFrame:rect];
        glass.cornerRadius=22;glass.contentView=view;surface=glass;
    }
    if(!surface){
        NSVisualEffectView *effect=[[NSVisualEffectView alloc]initWithFrame:rect];
        effect.blendingMode=NSVisualEffectBlendingModeBehindWindow;
        effect.material=NSVisualEffectMaterialHUDWindow;
        effect.state=NSVisualEffectStateActive;
        effect.wantsLayer=YES;effect.layer.cornerRadius=22;effect.layer.masksToBounds=YES;
        [effect addSubview:view];surface=effect;
    }
    view.autoresizingMask=NSViewWidthSizable|NSViewHeightSizable;
    editor.contentView=surface;[editor center];
    overlay=[[NSPanel alloc]initWithContentRect:NSMakeRect(0,0,24,24) styleMask:NSWindowStyleMaskBorderless|NSWindowStyleMaskNonactivatingPanel backing:NSBackingStoreBuffered defer:NO];
    overlay.opaque=NO;overlay.hasShadow=NO;overlay.backgroundColor=NSColor.clearColor;
    overlay.ignoresMouseEvents=YES;overlay.hidesOnDeactivate=NO;overlay.level=NSStatusWindowLevel;
    overlay.collectionBehavior=NSWindowCollectionBehaviorCanJoinAllSpaces|NSWindowCollectionBehaviorFullScreenAuxiliary|NSWindowCollectionBehaviorIgnoresCycle;
    sprite=[[NSImageView alloc]initWithFrame:overlay.contentView.bounds];sprite.imageScaling=NSImageScaleAxesIndependently;
    sprite.autoresizingMask=NSViewWidthSizable|NSViewHeightSizable;overlay.contentView=sprite;
    editor.delegate=self;
    setupKeys();
    [self installStatusMenu];
    NSNotificationCenter *events=NSWorkspace.sharedWorkspace.notificationCenter;
    for(NSString *event in @[NSWorkspaceDidActivateApplicationNotification,NSWorkspaceDidHideApplicationNotification,NSWorkspaceDidTerminateApplicationNotification,NSWorkspaceActiveSpaceDidChangeNotification]){
        [events addObserverForName:event object:nil queue:NSOperationQueue.mainQueue usingBlock:^(NSNotification *note){dispatch_async(dispatch_get_main_queue(),^{updateOverlay();});}];
    }
    [view refresh];
    if(smoke){
        updateOverlay();
        if(!view.image || !sprite.image || !overlay.ignoresMouseEvents || !overlay.visible)exit(22);
        if(overlay.keyWindow || ![overlay isKindOfClass:NSPanel.class])exit(26);
        if(fabs(NSMidX(overlay.frame)-NSMidX(displays.firstObject.frame))>1)exit(23);
        pp_event(7,0,0,1);updateOverlay();if(overlay.visible)exit(24);
        pp_event(7,0,0,1);pp_event(7,0,0,2);updateOverlay();if(!overlay.visible)exit(25);
        pp_app(NULL,NULL);pp_app("invalid.test.application","Test");pp_app("",NULL);
        pp_event(0,600,40,0);[view refresh];pp_event(0,365,291,0);
        updateOverlay();if(overlay.visible)exit(27);
        int flags[5]={0};
        if(!pp_overlay(flags,"invalid.test.application")||!flags[4])exit(30);
        [view refresh];pp_event(0,600,40,0);[view refresh];pp_event(0,360,189,0);
        updateOverlay();if(!overlay.visible)exit(28);
        if(statusItem.menu.numberOfItems!=5)exit(29);
        hideEditor();if(view.image||view.frames)exit(31);
        hidden=NO;[view refresh];if(!view.image)exit(32);
        NSLog(@"Pinpoint macOS smoke test passed on %@",NSStringFromClass(surface.class));
        exit(0);
    }
    pp_event(12,0,0,0);
    [NSTimer scheduledTimerWithTimeInterval:86400 repeats:YES block:^(NSTimer *timer){pp_event(12,0,0,0);}];
    [editor makeKeyAndOrderFront:nil];[editor makeFirstResponder:view];[NSApp activateIgnoringOtherApps:YES];updateOverlay();
}
-(void)windowDidBecomeKey:(NSNotification *)n{updateOverlay();}
-(void)windowDidResignKey:(NSNotification *)n{updateOverlay();}
-(void)windowDidMove:(NSNotification *)n{updateOverlay();}
-(void)windowDidChangeBackingProperties:(NSNotification *)n{[view refresh];updateOverlay();}
-(void)windowDidMiniaturize:(NSNotification *)n{releaseEditor();updateOverlay();}
-(void)windowDidDeminiaturize:(NSNotification *)n{[view refresh];updateOverlay();}
-(void)applicationDidChangeScreenParameters:(NSNotification *)n{readDisplays();[view refresh];updateOverlay();}
-(BOOL)applicationShouldHandleReopen:(NSApplication *)app hasVisibleWindows:(BOOL)visible{showEditor();return YES;}
-(void)applicationWillTerminate:(NSNotification *)n{pp_event(4,0,0,6);if(!smoke)pp_save();for(int i=0;i<3;i++)if(keys[i])UnregisterEventHotKey(keys[i]);}
@end
int pp_run(int test){
    @autoreleasepool{
        smoke=test;
        NSApplication *app=[NSApplication sharedApplication];
        [app setActivationPolicy:NSApplicationActivationPolicyRegular];
        __attribute__((objc_precise_lifetime)) Delegate *delegate=[Delegate new];
        app.delegate=delegate;
        [app run];
        app.delegate=nil;
    }
    return 0;
}
