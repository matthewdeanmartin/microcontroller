"""No paid requests. Exercise the same Shoji endpoints as a paired client."""
from client import LOCAL,ROOT,request,check
import subprocess
import time
import os

def exercise():
    check()
    code=request("/api/v1/pair",{})[0]["code"]
    _,cookie=request("/api/v1/login",{"code":code},False)
    assert cookie
    request("/api/v1/login",{"code":code},False,expected=403)
    def call(path,body=None,status=200):
        return request("/api/v1/"+path,body,False,cookie,status)[0]
    call("key",{"key":""},401)
    call("peers",{"name":"test","allow":True},401)
    request("/api/v1/peers",{"name":"bad.local/path","allow":True},expected=400)
    if LOCAL:
        assert "shed" in request("/api/v1/peers",{"name":"shed","allow":True})[0]["peers"]
        assert "shed" not in request("/api/v1/peers",{"name":"shed","allow":False})[0]["peers"]
    for name in ["home","memory","review","alarm","watch","gallary","inspect","inventory","investigate"]:
        assert call("shoji?scope=ops&page="+name)["schema"]=="shoji.ui/1"
    state=call("state")
    ops=call("state?scope=ops")
    assert len(ops["tools"])>len(state["tools"])
    assert "owner" not in state
    def run(steps,status=202):
        return call("run",{"mode":"workflow","scope":"ops","steps":steps},status)
    run([{"id":"x","tool":"health","arg":"https://other.example/"}],400)
    run([{"id":"x","tool":"clock","needs":["x"]}],400)
    call("run",{"mode":"agent","scope":"ops","text":"test"},400)
    run([{"id":"out","tool":"join","arg":"Preflight","needs":["math","time"]},{"id":"time","tool":"clock"},{"id":"math","tool":"calculate","arg":"6 * 7"}])
    time.sleep(.5)
    ops=call("state?scope=ops")
    assert any("math: 42" in e["text"] for e in ops["history"])
    assert call("state")["meter"]==state["meter"]
    if LOCAL:
        assert len(ops["gallary"])==len(state["gallary"])==6
        payload={"scope":"ops","recipe":"inventory","request_id":"a"*32}
        assert call("gallary",payload,202)["phase"]=="queued"
        path="runs?scope=ops&id="+payload["request_id"]
        for _ in range(40):
            result=call(path)
            if result["phase"]=="completed":
                break
            time.sleep(.05)
        assert "mastomini" in result["answer"] and not result["spent_nano"]
        assert call("gallary",payload,202)==result
        call("gallary",dict(payload,recipe="spend"),409)
        call("runs?scope=personal&id="+payload["request_id"],status=404)
        call("gallary",{"scope":"ops","recipe":"inspect","input":"untrusted"},400)
        call("gallary",{"scope":"personal","recipe":"meals","input":"rice"},400)
        assert call("state?scope=ops")["seq"]==ops["seq"]+2
        request("/api/v1/"+path,auth=False,expected=401)
        call("memory",{"scope":"personal","text":"An apricot on the windowsill"})
        assert call("search?q=apricot")
        assert not call("search?q=apricot&scope=ops")
        call("schedule",{"task":"reminder","scope":"personal","at":int(time.time())+2,"text":"Check the windowsill"})
        time.sleep(5)
        assert any(e["kind"]=="inbox" for e in call("state")["history"])
    call("logout",{})
    call("state",status=401)
    print("Pairing, revocation, DAG, scope, denial and cost checks passed")

if __name__=="__main__":
    if not LOCAL:
        raise SystemExit("For the board, explicitly invoke exercise()")
    import tempfile
    from pathlib import Path
    with tempfile.TemporaryDirectory() as tmp:
        local=Path(tmp)/".local"
        local.mkdir()
        (local/"sim-owner.sha256").write_bytes((ROOT/".local/sim-owner.sha256").read_bytes())
        for i in range(2):
            proc=subprocess.Popen([str(ROOT/"target/debug/tsukumogami.exe")],cwd=tmp,encoding="utf-8")
            try:
                time.sleep(.7)
                assert proc.poll() is None
                if i==0:
                    exercise()
                else:
                    assert request("/api/v1/search?q=apricot")[0]
                    status=request("/api/v1/gallary",{"scope":"ops","recipe":"inventory","request_id":"a"*32},expected=202)[0]
                    assert status["phase"]=="completed"
                    print("Restart persistence and request replay OK")
            finally:
                proc.terminate()
                proc.wait(timeout=10)
