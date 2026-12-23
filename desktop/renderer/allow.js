// Allow, wherever a request is shown (the HUD's cards, Home): the yes is for exactly what was shown (R16, R17).
import * as brain from './brain.js';
import { tokenOf, CHANGED } from './bots.js';
import { bots } from './botwire.js';
import { SHOWN } from './allowsize.js';


/** [token]: the request as it was drawn. If another one waits by now, nothing is allowed. True when it was allowed. */
export async function allowShown(id, token, toast) {
  const j = bots.job(id), a = j && j.approval;
  if (!a || tokenOf(a) !== token) { toast(CHANGED, 5000); return false; }
  if ((a.detail || a.what.length > SHOWN) && !(await brain.ui.confirm('Allow This?', a.what + (a.detail ? '\n\n' + a.detail : ''), 'Allow'))) return false;
  if (!bots.approve(id, true, false, null, token)) { toast(CHANGED, 5000); return false; }
  return true;
}
