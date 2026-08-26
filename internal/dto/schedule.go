package dto

import (
	"encoding/json"
	"strconv"
	"time"
)

type Lesson struct {
	LessonID       uint   `json:"lessonId"`
	Title          string `json:"title"`
	Cabinet        string `json:"cabinet"`
	Date           Date   `json:"date"`
	Teacher        string `json:"teacher"`
	Order          uint   `json:"order"`
	StudentGroupID uint   `json:"studentGroupID"`
}

type Replace struct {
	ReplaceID      uint    `json:"replaceId"`
	Title          *string `json:"title,omitempty" extensions:"x-nullable"`
	Cabinet        *string `json:"cabinet,omitempty" extensions:"x-nullable"`
	Teacher        *string `json:"teacher,omitempty" extensions:"x-nullable"`
	Date           Date    `json:"date"`
	Order          uint    `json:"order"`
	StudentGroupID uint    `json:"studentGroupID"`
}

type ScheduleLessonResponse struct {
	Title     string     `json:"title"`
	Cabinet   string     `json:"cabinet"`
	Teacher   string     `json:"teacher"`
	Order     uint       `json:"order"`
	StartTime HourMinute `json:"startTime"`
	EndTime   HourMinute `json:"endTime"`

	Replace *ScheduleReplaceResponse `json:"replace,omitempty"`
}

type ScheduleReplaceResponse struct {
	Title   *string `json:"title,omitempty"`
	Cabinet *string `json:"cabinet,omitempty"`
	Teacher *string `json:"teacher,omitempty"`
}

type ScheduleResponse struct {
	GroupID uint                     `json:"groupId"`
	Date    time.Time                `json:"date"`
	Lessons []ScheduleLessonResponse `json:"lessons"`
}

type DateResponse struct {
	Date Date `json:"date"`
}

type Date time.Time

func (d *Date) UnmarshalJSON(data []byte) error {
	s, err := strconv.Unquote(string(data))
	if err != nil {
		return err
	}
	t, err := time.Parse(time.DateOnly, s)
	if err != nil {
		return err
	}

	*d = Date(t)
	return nil

}

func (d Date) MarshalJSON() ([]byte, error) {
	return json.Marshal(time.Time(d).Format(time.DateOnly))
}
