"""Model the writer's ordinary non-forced push against a real disposable bare Git remote."""
from pathlib import Path
import subprocess
import tempfile
import unittest


def git(repo, *args, check=True):
    return subprocess.run(["git","-C",repo,"-c","user.name=fixture","-c","user.email=test@localhost",
                           *args],capture_output=True,check=check,text=True)


class TapRace(unittest.TestCase):
    def test_native_tested_formula_commit_rejects_concurrent_changes(self):
        with tempfile.TemporaryDirectory() as work:
            root=Path(work);origin=root/"remote.git";origin.mkdir()
            git(origin,"init","-q","--bare","-b","main")
            def clone(name):
                repo=root/name; git(root,"clone","-q",str(origin),str(repo));return repo
            main=clone("initial")
            (main/"Formula").mkdir(); (main/"Formula/codeweave.rb").write_text("head\n")
            git(main,"add",".");git(main,"commit","-qm","initial");git(main,"push","-q","origin","HEAD:refs/heads/main")
            writer=clone("writer");other=clone("maintainer")
            (writer/"Formula/codeweave.rb").write_text("tested stable\n")
            git(writer,"add","--","Formula/codeweave.rb");git(writer,"commit","-qm","stable")
            (other/"unrelated").write_text("keep this\n")
            git(other,"add","--","unrelated");git(other,"commit","-qm","concurrent")
            git(other,"push","-q","origin","HEAD:refs/heads/main")
            result=git(writer,"push","origin","HEAD:refs/heads/main",check=False)
            self.assertNotEqual(result.returncode,0)
            self.assertEqual(git(origin,"rev-parse","refs/heads/main").stdout,git(other,"rev-parse","HEAD").stdout)
            self.assertEqual(git(origin,"show","refs/heads/main:Formula/codeweave.rb").stdout,"head\n")
            self.assertEqual(git(origin,"show","refs/heads/main:unrelated").stdout,"keep this\n")
