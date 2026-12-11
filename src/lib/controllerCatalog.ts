import type { ComponentType } from 'svelte';
import {
  ArrowLeft,
  Camera,
  GalleryHorizontalEnd,
  House,
  Menu,
  Power,
  Volume1,
  Volume2,
  VolumeX,
} from 'lucide-svelte';
import type { MessageKey } from './i18n';
import type { ControllerButtonId, ControllerDock } from './types';
import {
  CONTROLLER_BUTTON_IDS,
  CONTROLLER_BUTTON_META,
} from './controllerPrefs';

export interface ControllerButtonMeta {
  id: ControllerButtonId;
  labelKey: MessageKey;
  icon: ComponentType;
  action: { kind: 'key'; keyCode: number } | { kind: 'screenshot' };
}

const ICONS: Record<ControllerButtonId, ComponentType> = {
  home: House,
  back: ArrowLeft,
  menu: Menu,
  screenshot: Camera,
  volumeUp: Volume2,
  volumeDown: Volume1,
  mute: VolumeX,
  power: Power,
  recents: GalleryHorizontalEnd,
};

function metaOf(id: ControllerButtonId): ControllerButtonMeta {
  const meta = CONTROLLER_BUTTON_META[id];
  return {
    id,
    labelKey: meta.labelKey,
    icon: ICONS[id],
    action:
      meta.kind === 'screenshot'
        ? { kind: 'screenshot' }
        : { kind: 'key', keyCode: meta.keyCode ?? 0 },
  };
}

/**
 * 控制器按钮目录：面板、配置弹窗与提示共用同一份图标 / 文案 / 动作映射。
 * 动作码只用于前端展示与测试；真正下发时后端还有一份白名单（不信任前端任意 keycode）。
 */
export const CONTROLLER_BUTTONS: Record<ControllerButtonId, ControllerButtonMeta> = {
  home: metaOf('home'),
  back: metaOf('back'),
  menu: metaOf('menu'),
  screenshot: metaOf('screenshot'),
  volumeUp: metaOf('volumeUp'),
  volumeDown: metaOf('volumeDown'),
  mute: metaOf('mute'),
  power: metaOf('power'),
  recents: metaOf('recents'),
};

export const CONTROLLER_DOCK_META: Record<
  ControllerDock,
  { labelKey: MessageKey; shortKey: MessageKey }
> = {
  left: { labelKey: 'controller.dock.left', shortKey: 'controller.dock.leftShort' },
  right: { labelKey: 'controller.dock.right', shortKey: 'controller.dock.rightShort' },
  bottom: { labelKey: 'controller.dock.bottom', shortKey: 'controller.dock.bottomShort' },
};

/** 目录完整性自检：九个 id 全部有映射。 */
export function missingControllerCatalogIds(): ControllerButtonId[] {
  return CONTROLLER_BUTTON_IDS.filter((id) => !CONTROLLER_BUTTONS[id]);
}
