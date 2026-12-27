import React from "react";
import ReactDOM from "react-dom/client";
import { BrowserRouter, NavLink, Route, Routes } from "react-router-dom";
import { useEffect } from "react";
import { api } from "./api";
import { useAppStore } from "./store";
import "./styles.css";
import { Dashboard } from "./pages/Dashboard";
import { Library } from "./pages/Library";
import { Prepare } from "./pages/Prepare";
import { Configure } from "./pages/Configure";
import { Network } from "./pages/Network";
import { Benchmarks } from "./pages/Benchmarks";
import { Performance } from "./pages/Performance";
import { Settings } from "./pages/Settings";

function Shell() {
  const theme = useAppStore((s) => s.theme);
  const setStreams = useAppStore((s) => s.setStreams);
  useEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);
  useEffect(() => {
    const ws = new WebSocket(`${location.protocol === "https:" ? "wss" : "ws"}://${location.host}/ws/metrics`);
    ws.onmessage = (ev) => {
      const msg = JSON.parse(ev.data);
      if (msg.streams) setStreams(msg.streams);
    };
    const timer = setInterval(() => {
      api.streams().then((data) => setStreams(data.streams)).catch(() => undefined);
    }, 1000);
    return () => {
      ws.close();
      clearInterval(timer);
    };
  }, [setStreams]);
  return (
    <div className="layout">
      <nav>
        <h1>Stream Simulator</h1>
        <NavLink to="/">Stream Dashboard</NavLink>
        <NavLink to="/library">Media Library</NavLink>
        <NavLink to="/prepare">Preparation Queue</NavLink>
        <NavLink to="/configure">Stream Configuration</NavLink>
        <NavLink to="/network">Network Configuration</NavLink>
        <NavLink to="/benchmarks">Benchmark Profiles</NavLink>
        <NavLink to="/performance">System Performance</NavLink>
        <NavLink to="/settings">Settings</NavLink>
      </nav>
      <main>
        <Routes>
          <Route path="/" element={<Dashboard />} />
          <Route path="/library" element={<Library />} />
          <Route path="/prepare" element={<Prepare />} />
          <Route path="/configure" element={<Configure />} />
          <Route path="/network" element={<Network />} />
          <Route path="/benchmarks" element={<Benchmarks />} />
          <Route path="/performance" element={<Performance />} />
          <Route path="/settings" element={<Settings />} />
        </Routes>
      </main>
    </div>
  );
}

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <BrowserRouter>
      <Shell />
    </BrowserRouter>
  </React.StrictMode>
);
