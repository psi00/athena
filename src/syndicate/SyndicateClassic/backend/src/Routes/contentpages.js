import express from "express";
import {clientBuild} from "../Utils/syndicateBuild.js";
import fs from "fs";
import path from "path";
import { fileURLToPath } from "url";
import Utils from "../Utils/Utils.js";

const app = express.Router();
const __dirname = path.dirname(fileURLToPath(import.meta.url));

app.get("/contentpages/ltms/:name", (req, res) => {
  const name = String(req.params.name || "");
  if (!/^(playground|solid-gold|50v50|one-shot)\.jpg$/.test(name)) return res.status(404).end();
  res.sendFile(path.join(__dirname, "../local/ContentPages/images/ltms", name));
});

app.get("/content/api/pages/*", async (req, res) => {
  const filePath = path.join(__dirname, "../local/ContentPages/Pages.json");
  const raw = fs.readFileSync(filePath, "utf-8");
  const Contentpages = JSON.parse(JSON.stringify(JSON.parse(raw)));

  const memory = Utils.GetVersion(req);
  const season = memory.season;
  const build = memory.build || "";

  let Language = "en";
  try {
    if (req.headers["accept-language"]) {
      Language = req.headers["accept-language"].includes("-") && req.headers["accept-language"] !== "es-419"
        ? req.headers["accept-language"].split("-")[0]
        : req.headers["accept-language"];
    }
  } catch {}

  if (!Contentpages.dynamicbackgrounds) {
    Contentpages.dynamicbackgrounds = {
      _title: "dynamicbackgrounds",
      _type: "DynamicBackgroundList",
      backgrounds: { backgrounds: [] }
    };
  }
  if (!Array.isArray(Contentpages.dynamicbackgrounds.backgrounds.backgrounds)) {
    Contentpages.dynamicbackgrounds.backgrounds.backgrounds = [];
  }

  const bgs = Contentpages.dynamicbackgrounds.backgrounds.backgrounds;

  while (bgs.length < 2) {
    bgs.push({ _type: "DynamicBackground", key: "lobby", stage: "season11" });
  }

  const mainStages = {10:"seasonx",11:"season11",12:"season12",13:"season13",14:"season14",15:"season15",16:"season16",17:"season17",18:"season18",19:"season19",20:"season20",21:"season21",22:"season22",23:"season23",24:"season24",25:"season25",26:"season26",27:"season27",28:"season28",29:"season29",30:"season30",31:"season31",32:"season32",33:"chapter6",34:"chapter6s2",35:"chapter6ms1",36:"chapter6s3",37:"chapter6s4"};
  const eventStages = {"11.10":"fortnitemares","11.30":"Galileo","11.31":"Galileo","11.40":"Winter19","11.50":"LoveAndWar","14.40":"halloween2020","15.10":"XmasStore2020","19.01":"winter2021","23.10":"winterfest2022","28.01":"winterfest2023","31.40":"fortnitemares2024","31.41":"fortnitemares2024","37.50":"fortnitemares2025","37.51":"fortnitemares2025"};

  bgs[0]._type = bgs[1]._type = "DynamicBackground";
  bgs[0].key = bgs[1].key = "lobby";
  bgs[0].stage = mainStages[season] || "";
  bgs[1].stage = eventStages[build] || bgs[0].stage;

  const client = clientBuild(req.headers['user-agent']);
  if(client==='4.5'){
    // LTM tiles go first in the menu list (Playground ends up top-row, ahead of the defaults).
    Contentpages.playlistinformation.playlist_info.playlists.unshift(
      {playlist_name:'Playlist_Playground',hidden:false,special_border:'None',_type:'FortPlaylistInfo'},
      {playlist_name:'Playlist_50v50',hidden:false,special_border:'None',_type:'FortPlaylistInfo'},
      {playlist_name:'Playlist_Test',display_name:'Rocket Event',display_subname:'Live Event',description:'Relive The Rocket Launch Live Event',hidden:false,special_border:'None',_type:'FortPlaylistInfo'});
  } else if(client==='10.40'){
    const playlists = [
      {playlist_name:'Playlist_Playground',display_name:'Playground',image:'http://127.0.0.1:3551/contentpages/ltms/playground.jpg'},
      {playlist_name:'Playlist_SolidGold_Solo',display_name:'Solid Gold',image:'http://127.0.0.1:3551/contentpages/ltms/solid-gold.jpg'},
      {playlist_name:'Playlist_50v50',display_name:'50v50',image:'http://127.0.0.1:3551/contentpages/ltms/50v50.jpg'},
      {playlist_name:'Playlist_Low_Solo',display_name:'One Shot',image:'http://127.0.0.1:3551/contentpages/ltms/one-shot.jpg'},
      {playlist_name:'Playlist_Unvaulted_Solo',display_name:'Unvaulted',hidden:false,_type:'FortPlaylistInfo'},
      {playlist_name:'Playlist_Close_Solo',display_name:'Close Quarters',hidden:false,_type:'FortPlaylistInfo'},
      {playlist_name:'Playlist_Respawn_20_Lava',display_name:'Floor Is Lava',hidden:false,_type:'FortPlaylistInfo'}
    ];
    // LTM tiles go first in the menu list (Playground ends up top-row, ahead of the defaults).
    Contentpages.playlistinformation.playlist_info.playlists.unshift(...playlists.map(p=>({...p,hidden:false,special_border:'None',_type:'FortPlaylistInfo'})));
  } else if(['5.10','6.20','7.40','8.50','9.40','10.31','11.00','12.50'].includes(client)){
    Contentpages.playlistinformation.playlist_info.playlists.unshift({playlist_name:'Playlist_Playground',display_name:'Playground',hidden:false,special_border:'None',_type:'FortPlaylistInfo'});
  }
  res.json(Contentpages);
});

export default app;