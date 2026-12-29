// Pinpoint's platform adapter. All rendering, hit testing and data live in Rust.
#import <AppKit/AppKit.h>
#import <Carbon/Carbon.h>
#import <GameController/GameController.h>
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>

extern void pp_layout(int *);
extern void pp_import(const char *);
extern int pp_preset(size_t,unsigned char *,size_t);
extern unsigned pp_controls(void);
extern int pp_game(int,int,int);

extern void pp_screen(size_t,size_t,int,int,unsigned,const char *);
extern void pp_binding(size_t,unsigned);
extern const unsigned char *pp_image(float,int *,int);
extern const unsigned char *pp_overlay(int *,const char *,int,float);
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

static NSImage *bitmap(const unsigned char *bytes,int w,int h,NSSize points,int inset){
    // NSImage owns an independent copy. Rust may evict its cache on minimize.
    NSData *data=[NSData dataWithBytes:bytes length:(NSUInteger)w*h*4];
    CGDataProviderRef provider=CGDataProviderCreateWithCFData((__bridge CFDataRef)data);
    CGColorSpaceRef rgb=CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGImageRef image=CGImageCreate(w,h,8,32,w*4,rgb,kCGImageAlphaPremultipliedLast|kCGBitmapByteOrder32Big,provider,NULL,false,kCGRenderingIntentDefault);
    if(inset){
        CGImageRef crop=CGImageCreateWithImageInRect(image,CGRectMake(inset,0,w-inset,h));
        CGImageRelease(image);image=crop;
    }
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

static NSSize logicalSize;
static NSRect beforeMini;
static BOOL resizing;
static void resizeEditor(const int *layout){
    NSSize size=NSMakeSize(layout[0],layout[1]);
    if(resizing || NSEqualSizes(size,logicalSize))return;
    resizing=YES;
    NSRect old=editor.frame;
    BOOL mini=layout[3];
    if(mini)beforeMini=old;
    else if(!NSIsEmptyRect(beforeMini)){old=beforeMini;beforeMini=NSZeroRect;}
    logicalSize=size;
    NSScreen *screen=editor.screen?:displays.firstObject;
    for(NSScreen *s in displays){
        if(NSPointInRect(NSMakePoint(NSMidX(old),NSMidY(old)),s.frame)){screen=s;break;}
    }
    NSRect visible=screen.visibleFrame;
    CGFloat scale=MIN(1.,MIN((NSWidth(visible)-20)/size.width,(NSHeight(visible)-20)/size.height));
    CGFloat w=round(size.width*scale),h=round(size.height*scale);
    CGFloat x=MAX(NSMinX(visible),MIN(NSMaxX(old)-w,NSMaxX(visible)-w));
    CGFloat y=MAX(NSMinY(visible),MIN(NSMaxY(old)-h,NSMaxY(visible)-h));
    editor.level=mini?NSFloatingWindowLevel:NSNormalWindowLevel;
    [editor setFrame:NSMakeRect(x,y,w,h) display:NO];
    resizing=NO;
}
static NSColorSampler *sampler;
static NSCursor *blankCursor;
static void setPracticeCursor(BOOL active){
    if(!active){[NSCursor.arrowCursor set];return;}
    if(!blankCursor)blankCursor=[[NSCursor alloc] initWithImage:[[NSImage alloc] initWithSize:NSMakeSize(1,1)] hotSpot:NSZeroPoint];
    [blankCursor set];
}

@implementation EditorView
-(BOOL)acceptsFirstResponder{return YES;}
-(void)refresh {
    if(hidden || editor.miniaturized){[self.frames invalidate]; self.frames=nil;return;}
    if(resizing)return;
    int dims[4]={0},layout[5]={0};
    pp_layout(layout);
    resizeEditor(layout);
    float scale=self.bounds.size.width/layout[0]*editor.backingScaleFactor;
    const unsigned char *buf=pp_image(scale,dims,!NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion);
    if(buf) self.image=bitmap(buf,dims[0],dims[1],self.bounds.size,dims[3]);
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
    if(code==7){
        NSOpenPanel *panel=NSOpenPanel.openPanel;
        panel.allowedContentTypes=@[UTTypePNG,UTTypeJPEG];
        panel.allowsMultipleSelection=NO;
        [panel beginSheetModalForWindow:editor completionHandler:^(NSModalResponse result){
            if(result==NSModalResponseOK)pp_import(panel.URL.fileSystemRepresentation);
            [view refresh];
        }];
        return;
    }
    if(code==8){
        updateOverlay();
        sampler=[NSColorSampler new];
        [sampler showSamplerWithSelectionHandler:^(NSColor *color){
            NSColor *rgb=[color colorUsingColorSpace:NSColorSpace.sRGBColorSpace];
            int value=rgb?((int)lround(rgb.redComponent*255)<<16)|((int)lround(rgb.greenComponent*255)<<8)|(int)lround(rgb.blueComponent*255):-1;
            sampler=nil;
            [view changed:pp_event(15,0,0,value)];
        }];
        return;
    }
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
    int x=lround(pt.x*logicalSize.width/self.bounds.size.width);
    int y=lround((self.isFlipped?pt.y:self.bounds.size.height-pt.y)*logicalSize.height/self.bounds.size.height);
    if(kind==0 && pp_event(10,x,y,0))refreshApps();
    if(kind==13){
        int hit=pp_event(13,x,y,v);
        if(hit<0){[self refresh];return;}
        if(!hit)return;
        NSMenu *menu=[NSMenu new];
        menu.autoenablesItems=NO;
        NSArray *items=@[@"Use preset",@"Rename",@"Duplicate",@"Copy sharing code",@"Game profiles",@"Test crosshair",@"Delete…"];
        int count=pp_event(18,0,0,0);
        for(int i=1;i<=7;i++){
            if(i==4 || i==7)[menu addItem:NSMenuItem.separatorItem];
            NSMenuItem *item=[menu addItemWithTitle:items[i-1] action:@selector(presetAction:) keyEquivalent:@""];
            item.target=self;item.tag=(hit-1)*10+i;
            item.enabled=!(i==3 && count>=9) && !(i==7 && count==1);
        }
        [NSMenu popUpContextMenu:menu withEvent:event forView:self];
        return;
    }
    [self changed:pp_event(kind,x,y,v)];
    if(kind==1){
        int cursor=pp_event(8,0,0,0);
        if(cursor==3){setPracticeCursor(YES);return;}
        [(cursor==1?NSCursor.pointingHandCursor:cursor==2?NSCursor.IBeamCursor:NSCursor.arrowCursor) set];
    }
}
-(void)presetAction:(NSMenuItem *)item{
    if(item.tag%10==5)refreshApps();
    [self changed:pp_event(14,(int)item.tag/10,0,(int)item.tag%10)];
}
-(void)rightMouseDown:(NSEvent *)e{[self handle:e kind:13 value:1];}
-(void)rightMouseUp:(NSEvent *)e{[self handle:e kind:13 value:0];}
-(void)rightMouseDragged:(NSEvent *)e{[self handle:e kind:1 value:0];}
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
        if([s isEqualToString:@"m"]){
            if(e.modifierFlags&NSEventModifierFlagShift)[self changed:pp_event(5,0,0,'m')];
            else [editor miniaturize:nil];
            return YES;
        }
        if([s isEqualToString:@"v"] && pp_event(9,0,0,0)){[self text:[NSPasteboard.generalPasteboard stringForType:NSPasteboardTypeString]];return YES;}
        if(s.length==1 && [@"zydrkb123456789" containsString:s]){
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
        case kVK_DownArrow:k=8;break;
        case kVK_LeftArrow:k=4;break;
        case kVK_UpArrow:k=7;break;
        case kVK_RightArrow:k=5;break;
        case kVK_F2:[self changed:pp_event(5,0,0,'r')];return;
        default:if(!(e.modifierFlags&NSEventModifierFlagCommand))[self text:e.characters];return;
    }
    if(k==2 && pp_event(10,0,0,1))refreshApps();
    [self changed:pp_event(4,0,(e.modifierFlags&NSEventModifierFlagShift)!=0,k)];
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
int pp_open_url(const char *url){
    return [NSWorkspace.sharedWorkspace openURL:[NSURL URLWithString:[NSString stringWithUTF8String:url]]];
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

// Use only registered hotkeys and mouse events needed by the enabled controls.
static EventHotKeyRef extraKeys[12];
static id aimGlobal,aimLocal,wheelGlobal,wheelLocal;
static unsigned controlMask;
static BOOL syncing;
static void handleGame(int key,int x,int y){
    int result=pp_game(key,x,y);
    if(result==1)[view changed:1];
    if(result==2)updateOverlay();
    if(result==5)[view refresh];
}
static void wheelMouse(NSEvent *e){
    if(e.type==NSEventTypeScrollWheel){
        if(e.scrollingDeltaY!=0)handleGame(14,e.scrollingDeltaY>0?-1:1,0);
    }else{
        handleGame(13,lround(e.deltaX),lround(e.deltaY));
    }
}
static void observeMouse(BOOL wheel,BOOL on){
    id global=wheel?wheelGlobal:aimGlobal;
    id local=wheel?wheelLocal:aimLocal;
    if(global)[NSEvent removeMonitor:global];
    if(local)[NSEvent removeMonitor:local];
    global=nil;local=nil;
    if(on){
        NSEventMask mask=wheel?
            (NSEventMaskMouseMoved|NSEventMaskLeftMouseDragged|NSEventMaskRightMouseDragged|NSEventMaskScrollWheel):
            (NSEventMaskRightMouseDown|NSEventMaskRightMouseUp);
        void (^receive)(NSEvent *)=^(NSEvent *e){
            if(wheel)wheelMouse(e);
            else handleGame(11,e.type==NSEventTypeRightMouseDown,0);
        };
        global=[NSEvent addGlobalMonitorForEventsMatchingMask:mask handler:receive];
        local=[NSEvent addLocalMonitorForEventsMatchingMask:mask handler:^NSEvent *(NSEvent *e){receive(e);return e;}];
    }
    if(wheel){wheelGlobal=global;wheelLocal=local;}
    else{aimGlobal=global;aimLocal=local;pp_game(11,on && (NSEvent.pressedMouseButtons & 2),0);}
}

static void bindControllers(void){
    BOOL enabled=(controlMask & (1u<<11))!=0;
    GCController.shouldMonitorBackgroundEvents=enabled;
    BOOL connected=NO;
    for(GCController *pad in GCController.controllers){
        GCExtendedGamepad *game=pad.extendedGamepad;
        if(!game)continue;
        connected=YES;
        game.dpad.left.pressedChangedHandler=nil;
        game.dpad.right.pressedChangedHandler=nil;
        if(!enabled)continue;
        pad.handlerQueue=dispatch_get_main_queue();
        __weak GCExtendedGamepad *weakGame=game;
        GCControllerButtonValueChangedHandler handler=^(GCControllerButtonInput *button,float value,BOOL pressed){
            GCExtendedGamepad *padState=weakGame;
            if(pressed && (padState.buttonOptions.isPressed || padState.buttonMenu.isPressed)){
                handleGame(12,button==padState.dpad.left?-1:1,0);
            }
        };
        game.dpad.left.pressedChangedHandler=handler;
        game.dpad.right.pressedChangedHandler=handler;
    }
    pp_game(16,connected,0);
}
static void syncControls(void){
    if(syncing)return;
    unsigned next=pp_controls();
    unsigned changed=next^controlMask;
    if(!changed)return;
    syncing=YES;
    controlMask=next;
    const int codes[]={kVK_ANSI_1,kVK_ANSI_2,kVK_ANSI_3,kVK_ANSI_4,kVK_ANSI_5,
        kVK_ANSI_6,kVK_ANSI_7,kVK_ANSI_8,kVK_ANSI_9,kVK_ANSI_H,kVK_ANSI_W,kVK_Escape};
    int missing=0;
    for(int i=0;i<12;i++){
        BOOL on=(next & (1u<<(i==11?13:i)))!=0;
        if(!on && extraKeys[i]){
            UnregisterEventHotKey(extraKeys[i]); extraKeys[i]=NULL;
            if(i==9)pp_game(9,0,0);
        }
        if(on && !extraKeys[i]){
            EventHotKeyID kid={'Ppnt',10+i};
            if(RegisterEventHotKey(codes[i],i==11?0:(controlKey|optionKey),kid,GetApplicationEventTarget(),0,&extraKeys[i])!=noErr)
                missing|=1<<i;
        }
    }
    pp_game(17,missing,0);
    if(changed&(1u<<11))bindControllers();
    if(changed&(1u<<12))observeMouse(NO,(next&(1u<<12))!=0);
    if(changed&(1u<<13))observeMouse(YES,(next&(1u<<13))!=0);
    syncing=NO;
}

static void releaseEditor(void){
    setPracticeCursor(NO);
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
        CGDirectDisplayID display=[s.deviceDescription[@"NSScreenNumber"] unsignedIntValue];
        CFUUIDRef uuid=CGDisplayCreateUUIDFromDisplayID(display);
        NSString *identifier=uuid?CFBridgingRelease(CFUUIDCreateString(NULL,uuid)):nil;
        if(uuid)CFRelease(uuid);
        pp_screen(i,displays.count,lround(s.frame.size.width*s.backingScaleFactor),lround(s.frame.size.height*s.backingScaleFactor),s.maximumFramesPerSecond,identifier.UTF8String);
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
    int info[6]={0};
    syncControls();
    NSRunningApplication *front=NSWorkspace.sharedWorkspace.frontmostApplication;
    const unsigned char *buf=pp_overlay(info,appID(front).UTF8String,editor.keyWindow && !hidden && !editor.miniaturized,editor.backingScaleFactor);
    syncControls();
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
    CGFloat size=info[5]?384:info[3]/d;
    NSRect frame=NSMakeRect(center.x-size/2,center.y-size/2,size,size);
    if(movedOnly&&overlay.visible&&NSEqualRects(frame,overlay.frame))return;
    [overlay setFrame:frame display:NO];
    sprite.image=bitmap(buf,info[3],info[3],frame.size,0);
    [overlay orderFrontRegardless];
}
static void updateOverlay(void){placeOverlay(NO);}
static OSStatus hotkey(EventHandlerCallRef handler,EventRef event,void *ref){
    EventHotKeyID kid={0};
    if(GetEventParameter(event,kEventParamDirectObject,typeEventHotKeyID,NULL,sizeof(kid),NULL,&kid)!=noErr||kid.signature!='Ppnt')return eventNotHandledErr;
    BOOL down=GetEventKind(event)==kEventHotKeyPressed;
    if(kid.id>=10){
        if(kid.id==21){if(down)handleGame(15,0,0);}
        else handleGame(kid.id-10,down,0);
        return noErr;
    }
    if(!down)return noErr;
    if(kid.id==3){
        if(editor.keyWindow && !editor.miniaturized)[editor miniaturize:nil];
        else showEditor();
    }else [view changed:pp_event(7,0,0,kid.id)];
    return noErr;
}
static void setupKeys(void){
    EventTypeSpec events[]={{kEventClassKeyboard,kEventHotKeyPressed},{kEventClassKeyboard,kEventHotKeyReleased}};
    InstallApplicationEventHandler(&hotkey,2,events,NULL,NULL);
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

@interface Delegate:NSObject<NSApplicationDelegate,NSWindowDelegate,NSMenuDelegate>
@end
@implementation Delegate
-(void)showPinpoint:(id)sender{pp_event(17,0,0,0);showEditor();}
-(void)showMini:(id)sender{pp_event(17,0,0,1);showEditor();}
-(void)selectPreset:(NSMenuItem *)item{[view changed:pp_event(14,(int)item.tag,0,1)];}
-(void)menuNeedsUpdate:(NSMenu *)menu{
    [menu removeAllItems];
    for(int i=0;i<9;i++){
        unsigned char text[96];
        int selected=pp_preset(i,text,sizeof(text));
        if(selected<0)break;
        NSMenuItem *item=[menu addItemWithTitle:[NSString stringWithUTF8String:(const char *)text] action:@selector(selectPreset:) keyEquivalent:@""];
        item.target=self; item.tag=i;
        item.state=selected?NSControlStateValueOn:NSControlStateValueOff;
    }
}
-(void)toggleSight:(id)sender{[view changed:pp_event(7,0,0,1)];}
-(void)nextSight:(id)sender{[view changed:pp_event(7,0,0,2)];}
-(void)installStatusMenu{
    statusItem=[NSStatusBar.systemStatusBar statusItemWithLength:NSSquareStatusItemLength];
    statusItem.button.image=[NSImage imageWithSystemSymbolName:@"scope" accessibilityDescription:@"Pinpoint"];
    if(!statusItem.button.image)statusItem.button.title=@"P";
    NSMenu *menu=[[NSMenu alloc] initWithTitle:@"Pinpoint"];
    [menu addItemWithTitle:@"Open Pinpoint" action:@selector(showPinpoint:) keyEquivalent:@""].target=self;
    [menu addItemWithTitle:@"Mini editor" action:@selector(showMini:) keyEquivalent:@""].target=self;
    NSMenu *presets=[[NSMenu alloc] initWithTitle:@"Presets"];
    presets.delegate=self;
    [menu addItemWithTitle:@"Presets" action:nil keyEquivalent:@""].submenu=presets;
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
    editor.contentView=surface;[editor center];logicalSize=NSMakeSize(1080,732);
    overlay=[[NSPanel alloc]initWithContentRect:NSMakeRect(0,0,24,24) styleMask:NSWindowStyleMaskBorderless|NSWindowStyleMaskNonactivatingPanel backing:NSBackingStoreBuffered defer:NO];
    overlay.opaque=NO;overlay.hasShadow=NO;overlay.backgroundColor=NSColor.clearColor;
    overlay.ignoresMouseEvents=YES;overlay.hidesOnDeactivate=NO;overlay.level=NSStatusWindowLevel;
    overlay.collectionBehavior=NSWindowCollectionBehaviorCanJoinAllSpaces|NSWindowCollectionBehaviorFullScreenAuxiliary|NSWindowCollectionBehaviorIgnoresCycle;
    sprite=[[NSImageView alloc]initWithFrame:overlay.contentView.bounds];sprite.imageScaling=NSImageScaleAxesIndependently;
    sprite.autoresizingMask=NSViewWidthSizable|NSViewHeightSizable;overlay.contentView=sprite;
    editor.delegate=self;
    setupKeys();
    [self installStatusMenu];
    for(NSString *event in @[GCControllerDidConnectNotification,GCControllerDidDisconnectNotification]){
        [NSNotificationCenter.defaultCenter addObserverForName:event object:nil queue:NSOperationQueue.mainQueue usingBlock:^(NSNotification *note){
            if(controlMask&(1u<<11)){bindControllers();[view refresh];}
        }];
    }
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
        int flags[6]={0};
        if(!pp_overlay(flags,"invalid.test.application",0,1.)||!flags[4])exit(30);
        [view refresh];pp_event(0,600,40,0);[view refresh];pp_event(0,360,189,0);
        updateOverlay();if(!overlay.visible)exit(28);
        if(statusItem.menu.numberOfItems!=7)exit(29);
        NSMenu *presets=[statusItem.menu itemAtIndex:2].submenu;
        [self menuNeedsUpdate:presets];
        if(presets.numberOfItems!=pp_event(18,0,0,0))exit(33);
        pp_event(5,0,0,'b');[view refresh];
        if(logicalSize.width!=928 || !view.image)exit(34);
        pp_event(5,0,0,'m');[view refresh];
        if(logicalSize.width!=368 || editor.level!=NSFloatingWindowLevel)exit(35);
        pp_event(4,0,0,1);[view refresh];
        if(logicalSize.width!=928 || editor.level!=NSNormalWindowLevel)exit(36);
        pp_event(5,0,0,'b');[view refresh];
        pp_event(5,0,0,'k');[view refresh];
        for(const char *q="testing";*q;q++)pp_event(3,0,0,*q);
        pp_event(4,0,0,2);[view refresh];
        if(pp_overlay(flags,"",1,1.))exit(37);
        for(int x=440;x<=860;x+=140){pp_event(0,x,38,0);[view refresh];}
        pp_event(0,55,38,0);[view refresh];
        if(!pp_overlay(flags,"",1,1.))exit(38);
        pp_event(0,80,608,0);[view refresh];
        pp_event(0,724,439,0);[view refresh];
        pp_event(0,688,637,0);[view refresh];
        pp_game(10,1,0);pp_game(13,60,0);
        if(!pp_overlay(flags,"",0,1.) || !flags[5])exit(39);
        pp_game(10,0,0);
        if(!pp_overlay(flags,"",0,1.) || flags[5])exit(40);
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
-(void)windowDidResignKey:(NSNotification *)n{setPracticeCursor(NO);[view changed:pp_event(16,0,0,0)];updateOverlay();}
-(void)windowDidMove:(NSNotification *)n{updateOverlay();}
-(void)windowDidChangeBackingProperties:(NSNotification *)n{[view refresh];updateOverlay();}
-(void)windowDidMiniaturize:(NSNotification *)n{releaseEditor();updateOverlay();}
-(void)windowDidDeminiaturize:(NSNotification *)n{[view refresh];updateOverlay();}
-(void)applicationDidChangeScreenParameters:(NSNotification *)n{readDisplays();logicalSize=NSZeroSize;[view refresh];updateOverlay();}
-(BOOL)applicationShouldHandleReopen:(NSApplication *)app hasVisibleWindows:(BOOL)visible{showEditor();return YES;}
-(void)applicationWillTerminate:(NSNotification *)n{pp_event(4,0,0,6);if(!smoke)pp_save();for(int i=0;i<3;i++)if(keys[i])UnregisterEventHotKey(keys[i]);
    for(int i=0;i<12;i++)if(extraKeys[i])UnregisterEventHotKey(extraKeys[i]);
}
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
