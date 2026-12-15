import type { Cli } from '@wae/commander';

import { renderMix } from '../../index.js';
import type { SfxMix } from '../../index.js';
import { readSpecFile } from '../spec-file.js';
import { emit } from './render-cmd.js';

export function registerMixCommand(cli: Cli): void {
    cli.command('mix', 'cli.cmd.mix')
        .option('--json', 'cli.opt.json')
        .action((options) => {
            const [specFile, out] = options._;
            if (!specFile || !out) {
                console.error('usage: open-sfx mix <mix.json> <out.wav>');
                return 2;
            }
            return emit(options, () => renderMix(readSpecFile<SfxMix>(specFile), out));
        });
}
