import { AbilityConstant, UIAbility, Want } from '@kit.AbilityKit';
import { window } from '@kit.ArkUI';

// `aa start -b io.github.sraw.youmo.testbed -a EntryAbility --ps page <page>` opens one page ("" the list)
function pageOf(want: Want): void {
  const page = want.parameters?.['page'];
  AppStorage.setOrCreate<string>('page', typeof page === 'string' ? page : '');
}

export default class EntryAbility extends UIAbility {
  onCreate(want: Want, _: AbilityConstant.LaunchParam): void {
    pageOf(want);
  }

  onNewWant(want: Want, _: AbilityConstant.LaunchParam): void {
    pageOf(want);
  }

  onWindowStageCreate(stage: window.WindowStage): void {
    stage.loadContent('pages/Index');
  }
}
