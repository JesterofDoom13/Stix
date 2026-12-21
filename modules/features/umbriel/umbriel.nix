{ inputs, config, ... }:
let
  fm = config.flake.meta.fm;
in
{
  flake.modules.nixos.umbriel = { pkgs, ... }: {
    imports = [ inputs.umbriel.nixosModules.default ];
    programs.umbriel.enable = true;
    environment.systemPackages = with pkgs; [
      xwayland-satellite
    ];
  };
  flake.modules.homeManager.umbriel = { pkgs, lib, ... }:
    let
      internalPanelOff = pkgs.writeShellApplication {
        name = "umbriel-internal-panel-off";
        text = ''
          for s in /sys/class/drm/card*-*/status; do
            case "$s" in *eDP*|*Writeback*) continue ;; esac
            if [ "$(cat "$s")" = connected ]; then
              # the IPC socket may not be up the instant autostart runs, so retry briefly
              for _ in 1 2 3 4 5; do
                umbriel msg output-disable eDP-1 && exit 0
                sleep 1
              done
              exit 1
            fi
          done
        '';
      };
    in
    {
      imports = [ inputs.umbriel.homeModules.default ];
      xdg.configFile = {
        "umbriel/effects/slide-down.glsl".text = ''
          vec4 animation(vec2 uv) {
            float shown = umbriel_direction > 0.0 ? umbriel_clamped_progress : 1.0 - umbriel_clamped_progress;
            vec2 from = vec2(uv.x, uv.y + 1.0 - shown)          return from.y > 1.0 ? vec4(0.0) : umbriel_sample(from);
          }
        '';
      };
      home.pointerCursor = {
        enable = true;
        package = pkgs.bibata-cursors;
        name = "Bibata-Modern-Classic";
        size = 24;
        gtk.enable = true;
        x11.enable = true;
      };

      gtk = {
        enable = true;
        iconTheme = {
          name = "Colloid";
          package = pkgs.colloid-icon-theme;
        };
      };
      programs.umbriel = {
        enable = true;
        settings = {
          scratchpad = [
            {
              name = "quake";
              spawn_when_empty = "ghostty --class=dev.jester.quake";
            }
            {
              name = "btop";
              spawn_when_empty = "ghostty --class=dev.jester.btop -e btop";
            }
            {
              name = "music";
              spawn_when_empty = "ghostty --class=dev.jester.lyre -e lyre";
            }
            {
              name = "chat";
              spawn_when_empty = "glide -P chat --no-remote --name glide-chat --class glide-chat --new-window https://www.facebook.com/messages/t --new-tab https://messages.google.com/web/u/1/conversations";
            }
          ];

          window_rule = [
            {
              match.app_id = "^dev[.]jester[.]quake$";
              default_scratchpad = "quake";
              default_floating_size = { width = 0.91; height = 0.7; };
              default_position = { x = 0; y = 0; anchor = "top"; };
            }
            {
              match.app_id = "^dev[.]jester[.]btop$";
              default_scratchpad = "btop";
              default_floating_size = { width = 0.91; height = 0.5; };
              default_position = { x = 0; y = 0; anchor = "top"; };
            }
            {
              match.app_id = "^dev[.]jester[.]lyre$";
              default_scratchpad = "music";
              default_floating_size = { width = 0.6; height = 0.333; };
              default_position = { x = 620; y = 550; anchor = "top"; };
            }
            {
              match.app_id = "net[.]venipa[.]ytmdesktop";
              default_scratchpad = "music";
              default_floating_size = { width = 0.91; height = 0.5; };
              default_position = { x = 0; y = 0; anchor = "top"; };
            }

            {
              match.app_id = "^glide-chat$";
              default_scratchpad = "chat";
              default_floating_size = { width = 0.91; height = 0.7; };
              default_position = { x = 0; y = 0; anchor = "top"; };
            }
          ];
          effects.preset.slide-down = {
            kind = "animation";
            shader = "effects/slide-down.glsl";
          };
          animation.scratchpad = {
            effect = "slide-down";
            dim = 0.0;
          };
          environment = {
            QT_QPA_PLATFORMTHEME = "qt6ct";
            SDL_VIDEODRIVER = "wayland";
          };
          general.autostart = [
            "noctalia"
            (lib.getExe internalPanelOff)
          ];
          general.xwayland = true;
          layout.gap = 5;
          appearance = {
            blur = {
              enabled = true;
            };
          };
          include.optional.files = [
            "~/.config/umbriel/noctalia.toml"
            "~/.config/umbriel/outputs.toml"
          ];
          input = {
            middle_click_paste = true;
            cursor = {
              theme = "Bibata-Modern-Classic";
              size = 24;
              hide_when_typing = true;
            };
            keyboard = {
              layout = "us";
              options = "caps:escape";
            };
          };
          output = {
            eDP-1 = {
              hdr = "auto";
              transform = "270";
              workspaces = "dynamic";
            };
            "Sony SONY AVSYSTEM 0x01010101" = {
              mode = "3840x2160@30";
              hdr = "auto";
              scale = 2.00;
              workspaces = "dynamic";
            };
          };
          keybinds = {
            # Master submapper
            # "Mod" = { action = "submap Mod"; repeat = false; };
            # "submap[Mod],Mod" = "submap reset";
            # "submap[Mod],Escape" = "submap reset";

            # Apps
            "Mod+Semicolon" = "spawn ghostty";
            "Mod+Apostrophe" = { action = "scratchpad-toggle quake"; repeat = false; };
            "Mod+P" = { action = "scratchpad-toggle btop"; repeat = false; };
            "Mod+U" = { action = "scratchpad-toggle chat"; repeat = false; };
            "Mod+B" = "spawn glide -P default";
            "Mod+E" = "spawn ${fm}";
            "Mod+G" = "spawn google-chrome";
            "Mod+Shift+G" = "spawn noctalia msg notification-show '{\"app_name\":\"Steam\",\"summary\":\"Gamescope\",\"body\":\"Launching into GameScope\",\"urgency\":\"critical\",\"timeout_ms\":4000,\"icon\":\"circle-check\"}' && sleep 3 && start-gamescope-session";

            # Noctalias and Umbriel integration
            "Mod+Slash" = "spawn noctalia msg plugin jester/umbriel-which-key:service all root";
            "Mod+X" = { action = "submap noctalia"; repeat = false; };
            "submap[noctalia],A" = { action = "spawn noctalia msg caffeine-toggle"; submap = "reset"; };
            "submap[noctalia],C" = { action = "spawn noctalia msg panel-toggle clipboard"; submap = "reset"; };
            "submap[noctalia],S" = { action = "spawn noctalia msg panel-toggle session"; submap = "reset"; };
            "submap[noctalia],P" = { action = "spawn noctalia msg panel-toggle icefish/phone-connect:details_floating"; submap = "reset"; };
            "submap[noctalia],M" = { action = "spawn noctalia msg panel-toggle control-center calendar"; submap = "reset"; };
            "submap[noctalia],Mod+X" = "submap reset";
            "submap[noctalia],Escape" = "submap reset";
            "submap[Mod],X" = "submap noctalia";

            ## Noctalias Media management
            "Mod+M" = { action = "spawn umbriel msg submap music && umbriel msg scratchpad-toggle music"; repeat = false; };
            "submap[music],Mod+M" = "spawn umbriel msg submap reset && umbriel msg scratchpad-toggle music";
            "submap[music],Escape" = "spawn umbriel msg submap reset && umbriel msg scratchpad-toggle music";
            "submap[music],H" = "spawn noctalia msg media previous";
            "submap[music],L" = "spawn noctalia msg media next";
            "submap[music],J" = "spawn noctalia msg media toggle";
            "submap[music],M" = "spawn noctalia msg panel-toggle control-center media";
            "submap[music],Mod+Shift+Escape" = { action = "shortcuts-inhibit-toggle"; allow_when_inhibited = true; repeat = false; };
            # "submap[music],P" = "spawn pear-desktop";
            "submap[music],Shift+J" = "spawn noctalia msg media volume-down 5";
            "submap[music],Shift+K" = "spawn noctalia msg media volume-up 5";


            # Window management
            "Mod+Q" = "window-close";
            "Alt+F4" = "window-close";

            ## Resizing
            "Mod+R" = { action = "submap resize"; repeat = false; };
            "submap[resize],Mod+R" = "submap reset";
            "submap[resize],Escape" = "submap reset";
            "submap[resize],H" = "window-modify-width-right -0.1";
            "submap[resize],L" = "window-modify-width-right 0.1";
            "submap[resize],Q" = "window-set-secondary-extent 0.25";
            "submap[resize],W" = "window-set-secondary-extent 0.33";
            "submap[resize],E" = "window-set-secondary-extent 0.5";
            "submap[resize],R" = "window-set-secondary-extent 0.66";
            "submap[resize],T" = "window-set-secondary-extent 0.75";
            "submap[resize],F" = "window-set-secondary-extent 1.0";

            "Mod+Equal" = "window-modify-width-right 0.1";
            "Mod+Minus" = "window-modify-width-right -0.1";
            "Mod+Shift+F" = "window-toggle-fullscreen";
            "Mod+F" = "window-toggle-maximize";

            ## Moving
            "Mod+H" = "window-focus-left";
            "Mod+L" = "window-focus-right";
            "Mod+K" = "window-focus-or-workspace-up";
            "Mod+J" = "window-focus-or-workspace-down";
            "Alt+Tab" = "window-focus-next";
            "Alt+Shift+Tab" = "window-focus-previous";
            "Mod+Comma" = "window-consume-left";
            "Mod+Ctrl+Comma" = "window-consume-from-left";
            "Mod+Period" = "window-consume-right";
            "Mod+Ctrl+Period" = "window-consume-from-right";

            "Mod+Shift+1" = "window-move-to-workspace 1";
            "Mod+Shift+2" = "window-move-to-workspace 2";
            "Mod+Shift+3" = "window-move-to-workspace 3";
            "Mod+Shift+4" = "window-move-to-workspace 4";
            "Mod+Shift+5" = "window-move-to-workspace 5";
            "Mod+Shift+6" = "window-move-to-workspace 6";
            "Mod+Shift+7" = "window-move-to-workspace 7";
            "Mod+Shift+8" = "window-move-to-workspace 8";
            "Mod+Shift+9" = "window-move-to-workspace 9";
            "Mod+Shift+J" = "window-move-or-workspace-down";
            "Mod+Shift+K" = "window-move-or-workspace-up";

            ## Shifting columns
            "Mod+Shift+H" = "column-move-left";
            "Mod+Shift+L" = "column-move-right";
            "Mod+C" = "column-center";
            "Mod+O" = "overview-toggle";

            # Workspaces
            "Mod+Ctrl+J" = "workspace-next";
            "Mod+Ctrl+K" = "workspace-previous";
            "Mod+1" = "workspace-switch 1";
            "Mod+2" = "workspace-switch 2";
            "Mod+3" = "workspace-switch 3";
            "Mod+4" = "workspace-switch 4";
            "Mod+5" = "workspace-switch 5";
            "Mod+6" = "workspace-switch 6";
            "Mod+7" = "workspace-switch 7";
            "Mod+8" = "workspace-switch 8";
            "Mod+9" = "workspace-switch 9";
            "Mod+Tab" = "output-focus-next";
            "Mod+Shift+Tab" = "spawn umbriel msg output-toggle eDP-1";

            # Misc
            # "Esc+1" = "spawn umbriel msg ouput-toggle eDP-1"; # Can't figure out what chord I want for this yet.
            "Mod+Space" = "spawn noctalia msg panel-toggle launcher";
            "Mod+Shift+Slash" = "cheatsheet-toggle";
            "Mod+Shift+W" = "spawn noctalia msg wallpaper-random"; # Change wallpaper when I want a new theme
            "Mod+Shift+Escape" = { action = "shortcuts-inhibit-toggle"; allow_when_inhibited = true; repeat = false; };

            # Special Keys
            "XF86AudioRaiseVolume" = {
              action = "spawn noctalia msg volume-up";
              allow_when_locked = true;
            };
            "XF86PowerOff" = {
              action = "spawn noctalia msg session lock-and-suspend";
              allow_when_locked = true;
            };
            "XF86AudioLowerVolume" = {
              action = "spawn noctalia msg volume-down";
              allow_when_locked = true;
            };
            "XF86AudioMute" = {
              action = "spawn noctalia msg volume-mute-toggle";
              allow_when_locked = true;
            };
            "XF86AudioMicMute" = {
              action = "spawn noctalia msg microphone-mute-toggle";
              allow_when_locked = true;
            };
            "XF86MonBrightnessUp" = {
              action = "spawn noctalia msg brightness-up 5";
              allow_when_locked = true;
            };
            "XF86MonBrightnessDown" = {
              action = "spawn noctalia msg brightness-down 5";
              allow_when_locked = true;
            };
            "XF86AudioNext" = {
              action = "spawn noctalia msg media next";
              allow_when_locked = true;
            };
            "XF86AudioPause" = {
              action = "spawn noctalia msg media toggle";
              allow_when_locked = true;
            };
            "XF86AudioPlay" = {
              action = "spawn noctalia msg media toggle";
              allow_when_locked = true;
            };
            "XF86AudioPrev" = {
              action = "spawn noctalia msg media previous";
              allow_when_locked = true;
            };
          };
        };
      };
    };
}
