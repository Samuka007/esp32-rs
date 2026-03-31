use anyhow::Result;
use embedded_svc::http::Method;
use embedded_svc::io::{Read, Write};
use embedded_svc::wifi::{AccessPointConfiguration, Configuration};
use esp_idf_hal::prelude::*;
use esp_idf_svc::eventloop::EspSystemEventLoop;
use esp_idf_svc::http::server::{Configuration as HttpConfig, EspHttpServer};
use esp_idf_svc::nvs::EspDefaultNvsPartition;
use esp_idf_svc::wifi::EspWifi;
use esp_idf_sys as _;
use std::io::BufRead;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

// WiFi AP 配置
const SSID: &str = "ChatBox-<00110577>";
const RECORD_SEP: char = '\x1E';

// 聊天消息存储
struct ChatStorage {
    messages: Vec<String>,
}

impl ChatStorage {
    fn new() -> Self {
        Self {
            messages: Vec::new(),
        }
    }

    fn add_message(&mut self, msg: String) {
        // 移除记录分隔符
        let clean_msg = msg.replace(RECORD_SEP, "");
        if !clean_msg.is_empty() {
            self.messages.push(clean_msg);
            // 限制存储数量
            if self.messages.len() > 100 {
                self.messages.remove(0);
            }
        }
    }

    fn get_all(&self) -> String {
        self.messages.join(&RECORD_SEP.to_string())
    }

    fn clear(&mut self) {
        self.messages.clear();
    }
}

// HTML 页面 - 从原始 Arduino 代码转换
const HTML_PAGE: &str = r##"<!DOCTYPE html>
<html>
<head>
    <meta charset="utf-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0, user-scalable=1.0, minimum-scale=1.0, maximum-scale=1.0">
</head>
<body>
    <div><p><b>ChatterBox</b></p></div>
    <noscript>
        <p>Sorry, you'll need javascript to submit a post... but here's what people have been saying:</p>
        <iframe sandbox src="./posts"></iframe>
    </noscript>
    <div id="l"></div>
    <div id="f">
        <textarea type="text" id="t"></textarea><button id="s">Post</button>
    </div>

    <script type="text/javascript">
        var log=console.error;
        var $=i=>document.getElementById(i);
        var ready=true;
        
        g=()=>{
            if(!ready){return;}
            fetch('./posts')
                .then(r=>r.text())
                .then((t)=>{
                    $('l').innerHTML=t
                        .split('\u001e')
                        .map(s=>s.replace(/</g,'&lt;'))
                        .map(s=>s.replace(/>/g,'&gt;'))
                        .map(s=>s.replace(/\n/g,'<br>'))
                        .map(s=>'<p>'+s+'</p>')
                        .join('');
                    ready=true;
                })
                .catch((e)=>{
                    log(e);
                    ready=true;
                });
        };
        
        g();
        setInterval(g,1000);
        
        $('s').addEventListener('click',e=>{
            fetch('./post',{method:'POST',body:$('t').value})
                .then(r=>{
                    $('t').value='';
                    g();
                })
                .catch(e=>{
                    log(e);
                    g();
                })
        });
    </script>
    
    <style type="text/css">
        div{width:100%;display:block;}
        #f{display:flex;align-items:stretch;height:50px;}
        p{border-bottom:solid 1px rgba(0,0,0,0.1);padding:1em;margin:0;word-wrap:break-word;}
        textarea{flex:1 0 auto;padding:0;line-height:50px;}
        html,body{width:100%;min-height:100%;margin:0;padding:0;font-size:20px;
            font-family:-apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif;}
        body{display:flex;flex-direction:column;}
        textarea,button{font-size:20px;height:50px;}
        button{padding:0 1em;}
    </style>
</body>
</html>"##;

fn main() -> Result<()> {
    esp_idf_sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();

    log::info!("Lab05 ChatterBox Starting...");

    let peripherals = Peripherals::take()?;
    let sysloop = EspSystemEventLoop::take()?;
    let nvs = EspDefaultNvsPartition::take()?;

    // 初始化存储
    let storage = Arc::new(Mutex::new(ChatStorage::new()));

    // 配置 WiFi AP
    log::info!("Setting up WiFi AP: {}", SSID);
    let mut wifi = EspWifi::new(peripherals.modem, sysloop.clone(), Some(nvs))?;

    let ap_config = AccessPointConfiguration {
        ssid: SSID.into(),
        password: "".into(), // 开放网络
        ssid_hidden: false,
        channel: 1,
        ..Default::default()
    };

    wifi.set_configuration(&Configuration::AccessPoint(ap_config))?;
    wifi.start()?;

    log::info!("WiFi AP started");
    log::info!("SSID: {}", SSID);
    log::info!("Connect to http://192.168.4.1");

    // 创建 HTTP 服务器
    let mut server = EspHttpServer::new(&HttpConfig::default())?;

    // 主页
    server.fn_handler("/", Method::Get, |req| {
        req.into_ok_response()?.write_all(HTML_PAGE.as_bytes())?;
        Ok(())
    })?;

    // index.html
    server.fn_handler("/index.html", Method::Get, |req| {
        req.into_ok_response()?.write_all(HTML_PAGE.as_bytes())?;
        Ok(())
    })?;

    // 获取消息
    let storage_get = storage.clone();
    server.fn_handler("/posts", Method::Get, move |req| {
        let messages = storage_get.lock().unwrap().get_all();
        req.into_ok_response()?.write_all(messages.as_bytes())?;
        Ok(())
    })?;

    // 发布消息
    let storage_post = storage.clone();
    server.fn_handler("/post", Method::Post, move |mut req| {
        let mut body = String::new();
        req.read_to_string(&mut body)?;

        log::info!("New message: {}", body);
        storage_post.lock().unwrap().add_message(body);

        req.into_ok_response()?.write_all(b"")?;
        Ok(())
    })?;

    log::info!("HTTP server started on port 80");
    log::info!("Type 'c' in serial monitor to clear messages");

    // 主循环 - 检查串口输入
    loop {
        // 简单的清除功能可以通过重启实现
        // 实际应用中可以使用 UART 读取
        thread::sleep(Duration::from_secs(1));
    }
}
