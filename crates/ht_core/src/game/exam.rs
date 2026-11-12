//! The Final Exam: the Jury asks about memories from the run.

use super::*;

impl Game {
    pub fn exam_answer(&mut self, index: usize) -> ActionResult {
        let Phase::FinalExam(exam) = &self.phase else {
            return Err("There is no exam right now.".into());
        };
        if index >= exam.options.len() {
            return Err("No such answer.".into());
        }
        let Phase::FinalExam(mut exam) = std::mem::replace(&mut self.phase, Phase::Node) else {
            unreachable!()
        };
        let cfg = self.data.config.final_exam.clone();
        if index == exam.correct {
            let roll = self.rng.die(20) as i32;
            let bonus = self.student.grades - 10;
            let total = roll + bonus;
            let ok = roll == 20 || (roll != 1 && total >= cfg.target);
            self.present_roll(
                20,
                roll as u32,
                format!(
                    "d20: {roll} {bonus:+} grades = {total} vs {} · {}",
                    cfg.target,
                    if ok {
                        "the Jury nods"
                    } else {
                        "the Jury frowns"
                    }
                ),
            );
            self.say(format!(
                "Correct. Now say it convincingly — d20: {roll} {bonus:+} grades = {total} vs {} → {}",
                cfg.target,
                if ok { "the Jury nods" } else { "the Jury frowns" }
            ));
            if ok {
                exam.resolve -= 1;
            }
        } else {
            self.say(format!(
                "That never happened. The Jury looks at each other. (It was: “{}”)",
                exam.options[exam.correct]
            ));
        }
        exam.patience -= 1;
        if exam.resolve <= 0 {
            self.set_end(EndingCause::Graduated);
        } else if exam.patience <= 0 {
            self.set_end(EndingCause::FailedExam);
        } else {
            self.next_question(&mut exam);
            self.phase = Phase::FinalExam(exam);
        }
        self.settle();
        Ok(())
    }

    pub(crate) fn start_exam(&mut self) {
        let data = Arc::clone(&self.data);
        let cfg = &data.config.final_exam;
        self.say(format!("════ {} ════\n{}", cfg.name, cfg.text));
        let mut exam = Exam {
            resolve: cfg.resolve,
            patience: cfg.patience,
            question: String::new(),
            options: Vec::new(),
            correct: 0,
            asked: Vec::new(),
        };
        self.next_question(&mut exam);
        self.phase = Phase::FinalExam(exam);
    }

    pub(crate) fn next_question(&mut self, exam: &mut Exam) {
        if exam.asked.len() >= self.memories.len() {
            exam.asked.clear();
        }
        let fresh: Vec<usize> = (0..self.memories.len())
            .filter(|i| !exam.asked.contains(i))
            .collect();
        let i = *self
            .rng
            .pick(&fresh)
            .expect("the arrival memory is always there");
        exam.asked.push(i);
        let m = self.memories[i].clone();

        let cfg = &self.data.config.final_exam;
        let mut pool: Vec<String> = cfg.decoys.clone();
        pool.push(cfg.arrival.answer.replace("{starting_money}",&self.nationality.map_or(self.data.config.start_money,|n|n.profile().starting_money(self.data.config.start_money)).to_string()));
        pool.push(cfg.eviction.answer.clone());
        pool.extend(
            self.data
                .enemies
                .values()
                .filter_map(|e| e.memory.as_ref().map(|m| m.answer.clone())),
        );
        pool.sort();
        pool.dedup();
        pool.retain(|a| *a != m.answer);
        self.rng.shuffle(&mut pool);
        pool.truncate(2);
        pool.push(m.answer.clone());
        self.rng.shuffle(&mut pool);

        exam.correct = pool
            .iter()
            .position(|a| *a == m.answer)
            .expect("just added");
        exam.question = m.question;
        exam.options = pool;
    }
}
