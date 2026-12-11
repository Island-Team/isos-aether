import type { SettingDefinition } from '../../../../contract/isos/client/isos.v0.1.6';

/** 卡片上的两个分区。 */
export type CardSlot = 'primary' | 'environment';

export interface CardField {
  slot: CardSlot;
  field: SettingDefinition;
}

/** 环境配置只认这几类名字，避免把随便一个字符串字段搬上卡片。 */
const ENVIRONMENT_NAMES = new Set(['service_url', 'endpoint', 'address', 'host', 'url', 'model', 'model_alias', 'model_name']);
/** 每个分区最多三个字段，控制卡片高度。 */
const MAX_PER_SLOT = 3;

/**
 * 从节点类型已声明的设置里挑出卡片上要显示的字段。
 *
 * 主配置：带 selector 的设置（硬件/资源绑定本来就是声明出来的），按声明顺序。
 * 环境配置：string/endpoint 且名字命中白名单的设置，按声明顺序。
 * 不做任何猜测：没命中就返回空数组，卡片保持原样。
 */
export function pickCardFields(settings: SettingDefinition[] = []): CardField[] {
  const primary: CardField[] = [];
  const environment: CardField[] = [];
  for (const field of settings) {
    if (field.selector) {
      if (primary.length < MAX_PER_SLOT) primary.push({ slot: 'primary', field });
      continue;
    }
    if (environment.length >= MAX_PER_SLOT) continue;
    if (field.data_type !== 'string' && field.data_type !== 'endpoint') continue;
    if (!ENVIRONMENT_NAMES.has(field.name.toLowerCase())) continue;
    environment.push({ slot: 'environment', field });
  }
  return [...primary, ...environment];
}
