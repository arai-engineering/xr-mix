import {defineConfig} from '@playwright/test'

declare const process: {platform:string}
const cleanEnv=process.platform==='win32'?'set "XR_MIXER=" && set "XR_PROFILE=" && ':'env -u XR_MIXER -u XR_PROFILE '
const baseURL='http://127.0.0.1:18787'
export default defineConfig({
  testDir:'./tests',
  workers:1,
  projects:[
    {name:'chromium',use:{browserName:'chromium'}},
    {name:'webkit-phone',use:{browserName:'webkit',hasTouch:true,isMobile:true,viewport:{width:390,height:844}},grep:/Phone layout/}
  ],
  use:{baseURL,viewport:{width:1440,height:900}},
  webServer:{
    command:cleanEnv+'cargo run --locked -- --home .local/ui-test serve --demo --listen 127.0.0.1:18787',
    cwd:'..',
    url:baseURL,
    timeout:240000,
    reuseExistingServer:false
  }
})
